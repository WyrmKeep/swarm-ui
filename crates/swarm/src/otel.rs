use std::process::ExitCode;

use serde_json::{Value, json};
use swarm_tape::{Ended, Line, Ms, Phase, Reel, Row, Run, SeatView, Swarm};

use crate::cmd::Args;
use crate::{report, text};

const GENAI_SEMCONV_VERSION: &str = "0.1.0";
const GENAI_SCHEMA_BASE: &str = "https://opentelemetry.io/schemas/semconv-genai-dev/";
const GENAI_SCHEMA_SUFFIX: &str = "-dev";
const SERVICE: &str = "swarm";
const SCOPE: &str = "swarm";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const FORMATS: &str = "export needs a format; the formats are: --otel (the tape as an OTLP/JSON trace, to POST to /v1/traces)";
const OPERATION_WORKFLOW: &str = "invoke_workflow";
const OPERATION_AGENT: &str = "invoke_agent";
const OPERATION_TOOL: &str = "execute_tool";
const SEAT_FAILED: &str = "seat_failed";
const KIND_INTERNAL: u8 = 1;
const STATUS_UNSET: u8 = 0;
const STATUS_ERROR: u8 = 2;
const NANOS_PER_MS: u64 = 1_000_000;
const MICROS_PER_DOLLAR: f64 = 1_000_000.0;
const FNV_BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
const HALF_BITS: u32 = 64;
const ROOT_KEY: &str = "swarm";

fn string(key: &str, value: &str) -> Value {
    json!({"key": key, "value": {"stringValue": value}})
}

fn int(key: &str, value: i64) -> Value {
    json!({"key": key, "value": {"intValue": value.to_string()}})
}

fn double(key: &str, value: f64) -> Value {
    json!({"key": key, "value": {"doubleValue": value}})
}

fn flag(key: &str, value: bool) -> Value {
    json!({"key": key, "value": {"boolValue": value}})
}

fn whole(value: impl TryInto<i64>) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

fn dollars(micros: u64) -> f64 {
    micros as f64 / MICROS_PER_DOLLAR
}

fn nanos(ms: Ms) -> String {
    ms.saturating_mul(NANOS_PER_MS).to_string()
}

fn fnv(parts: &[&[u8]]) -> u128 {
    parts
        .iter()
        .flat_map(|part| part.iter())
        .fold(FNV_BASIS, |hash, byte| {
            (hash ^ u128::from(*byte)).wrapping_mul(FNV_PRIME)
        })
}

fn trace_id(reel: &Reel) -> u128 {
    let opening = reel
        .rows()
        .iter()
        .find_map(Row::applied)
        .map(Line::to_bytes)
        .unwrap_or_default();
    fnv(&[&opening])
}

fn span_id(trace: u128, key: &str) -> String {
    let hash = fnv(&[&trace.to_be_bytes(), key.as_bytes()]);
    format!("{:016x}", (hash ^ (hash >> HALF_BITS)) as u64)
}

fn unset() -> Value {
    json!({"code": STATUS_UNSET})
}

fn error(message: &str) -> Value {
    json!({"code": STATUS_ERROR, "message": message})
}

fn seat_key(name: &str) -> String {
    format!("seat:{name}")
}

struct Span {
    key: String,
    parent: Option<String>,
    name: String,
    start: Ms,
    end: Ms,
    attributes: Vec<Value>,
    status: Value,
}

impl Span {
    fn json(&self, trace: u128) -> Value {
        json!({
            "traceId": format!("{trace:032x}"),
            "spanId": span_id(trace, &self.key),
            "parentSpanId": self.parent.as_deref().map_or_else(String::new, |key| span_id(trace, key)),
            "name": self.name,
            "kind": KIND_INTERNAL,
            "startTimeUnixNano": nanos(self.start),
            "endTimeUnixNano": nanos(self.end),
            "attributes": self.attributes,
            "status": self.status,
        })
    }
}

fn root(swarm: &Swarm, opened: Ms, last: Ms) -> Span {
    let tally = swarm.tally();
    let phase = swarm.phase(last, text::STALL_AFTER);
    let lead = swarm.lead();
    let mut attributes = vec![
        string("gen_ai.operation.name", OPERATION_WORKFLOW),
        string(
            "swarm.goal",
            swarm.goal().map_or("", |goal| goal.title.as_str()),
        ),
        string("swarm.phase", text::phase_word(phase)),
        flag("swarm.open", swarm.outcome().is_none()),
        int("swarm.seats", i64::from(tally.seats)),
        int("swarm.seats.done", i64::from(tally.done)),
        int("swarm.seats.failed", i64::from(tally.failed)),
        int("swarm.seats.cancelled", i64::from(tally.cancelled)),
        int("swarm.posts", i64::from(swarm.posts())),
    ];
    if let Some(outcome) = swarm.outcome() {
        attributes.push(string("swarm.outcome", outcome));
    }
    if swarm.spent() > 0 {
        attributes.push(double("swarm.cost.usd", dollars(swarm.spent())));
    }
    if swarm.budget() > 0 {
        attributes.push(double("swarm.budget.usd", dollars(swarm.budget())));
    }
    if lead.tokens() > 0 {
        attributes.push(int(
            "swarm.coordinator.input_tokens",
            whole(report::prompt_tokens(&lead)),
        ));
        attributes.push(int("swarm.coordinator.output_tokens", whole(lead.output)));
    }
    if lead.micros > 0 {
        attributes.push(double("swarm.coordinator.cost.usd", dollars(lead.micros)));
    }
    let status = if phase == Phase::Error {
        error(&text::headline(swarm, phase))
    } else {
        unset()
    };
    Span {
        key: ROOT_KEY.to_owned(),
        parent: None,
        name: OPERATION_WORKFLOW.to_owned(),
        start: opened,
        end: last,
        attributes,
        status,
    }
}

fn seat_span(seat: SeatView<'_>, run: &Run, end: Ms, calls: usize) -> Span {
    let usage = seat.usage();
    let mut attributes = vec![
        string("gen_ai.operation.name", OPERATION_AGENT),
        string("gen_ai.agent.name", seat.name()),
    ];
    if !run.model.is_empty() {
        attributes.push(string("gen_ai.request.model", &run.model));
    }
    if usage.tokens() > 0 {
        attributes.push(int(
            "gen_ai.usage.input_tokens",
            whole(report::prompt_tokens(&usage)),
        ));
        attributes.push(int("gen_ai.usage.output_tokens", whole(usage.output)));
        attributes.push(int(
            "gen_ai.usage.cache_read.input_tokens",
            whole(usage.cache_read),
        ));
        attributes.push(int(
            "gen_ai.usage.cache_write.input_tokens",
            whole(usage.cache_write),
        ));
    }
    attributes.extend([
        string("swarm.thread", seat.thread()),
        string("swarm.profile", &run.profile),
        string("swarm.stage", text::stage_word(seat.stage())),
        int("swarm.posts", i64::from(seat.said())),
        int("swarm.tool_calls", whole(calls)),
    ]);
    if usage.micros > 0 {
        attributes.push(double("swarm.cost.usd", dollars(usage.micros)));
    }
    if let Some(checked) = seat.checked() {
        attributes.push(int("swarm.check.exit", i64::from(checked.exit)));
        attributes.push(int("swarm.check.ms", whole(checked.ms)));
    }
    let status = match seat.ended() {
        Some((_, Ended::Done { summary, .. })) => {
            attributes.push(string("swarm.summary", summary));
            unset()
        }
        Some((_, Ended::Failed { error: message, .. })) => {
            attributes.push(string("error.type", SEAT_FAILED));
            error(message)
        }
        Some((_, Ended::Cancelled { reason, .. })) => {
            attributes.push(string("swarm.reason", reason));
            unset()
        }
        None => unset(),
    };
    Span {
        key: seat_key(seat.name()),
        parent: Some(ROOT_KEY.to_owned()),
        name: format!("{OPERATION_AGENT} {}", seat.name()),
        start: run.at,
        end,
        attributes,
        status,
    }
}

fn tool_spans(seat: &str, notes: &[report::Note<'_>], end: Ms) -> Vec<Span> {
    notes
        .iter()
        .enumerate()
        .filter_map(|(at, note)| {
            let tool = note.tool?;
            Some(Span {
                key: format!("tool:{seat}:{at}"),
                parent: Some(seat_key(seat)),
                name: format!("{OPERATION_TOOL} {tool}"),
                start: note.at,
                end: notes.get(at + 1).map_or(end, |next| next.at),
                attributes: vec![
                    string("gen_ai.operation.name", OPERATION_TOOL),
                    string("gen_ai.tool.name", tool),
                    string("gen_ai.agent.name", seat),
                    string("swarm.note", note.text),
                ],
                status: unset(),
            })
        })
        .collect()
}

fn spans(reel: &Reel) -> Vec<Span> {
    let swarm = reel.live();
    let (opened, last) = swarm.span().unwrap_or_default();
    let by_seat = report::notes(reel);
    let mut spans = vec![root(swarm, opened, last)];
    for seat in swarm.seats() {
        let Some(run) = seat.run() else {
            continue;
        };
        let end = seat.ended().map_or(last, |(at, _)| at);
        let notes = by_seat.get(seat.name()).map_or(&[][..], Vec::as_slice);
        spans.push(seat_span(seat, run, end, report::tool_calls(notes)));
        spans.extend(tool_spans(seat.name(), notes, end));
    }
    spans
}

fn document(reel: &Reel) -> Value {
    let trace = trace_id(reel);
    let schema = format!("{GENAI_SCHEMA_BASE}{GENAI_SEMCONV_VERSION}{GENAI_SCHEMA_SUFFIX}");
    json!({
        "resourceSpans": [{
            "resource": {"attributes": [
                string("service.name", SERVICE),
                string("service.version", VERSION),
            ]},
            "scopeSpans": [{
                "scope": {
                    "name": SCOPE,
                    "version": VERSION,
                    "attributes": [string("swarm.semconv.genai.version", GENAI_SEMCONV_VERSION)],
                },
                "schemaUrl": schema,
                "spans": spans(reel).iter().map(|span| span.json(trace)).collect::<Vec<_>>(),
            }],
        }],
    })
}

pub fn run(args: &Args) -> Result<ExitCode, String> {
    if !args.has("otel") {
        return Err(FORMATS.to_owned());
    }
    println!("{}", document(&report::load(args)?));
    Ok(ExitCode::SUCCESS)
}
