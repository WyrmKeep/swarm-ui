use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const BASE: u64 = 1_800_000_000_000;
const SECOND: u64 = 1000;
const SKEWED_FAIL: u64 = 48;
const NANOS_PER_MS: u128 = 1_000_000;
const ERROR_STATUS: u64 = 2;
const TRACE_HEX: usize = 32;
const SPAN_HEX: usize = 16;

struct Bench {
    home: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("swarm-export-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        std::fs::create_dir_all(&home).expect("scratch home");
        Self { home }
    }

    fn tape(&self, name: &str, lines: &[Value]) -> PathBuf {
        let path = self.home.join(format!("{name}.jsonl"));
        let mut text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        text.insert_str(0, "this line is not a tape line\n");
        std::fs::write(&path, text).expect("write tape");
        path
    }

    fn append(&self, tape: &Path, line: &Value) {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(tape)
            .expect("open tape");
        writeln!(file, "{line}").expect("append line");
    }

    fn run(&self, args: &[&str], tape: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_swarm"))
            .args(args)
            .arg("--tape")
            .arg(tape)
            .current_dir(&self.home)
            .env("SWARM_HOME", &self.home)
            .env("HOME", &self.home)
            .env("TZ", "UTC")
            .env_remove("SWARM_TAPE")
            .stdin(Stdio::null())
            .output()
            .expect("swarm")
    }

    fn ok(&self, args: &[&str], tape: &Path) -> String {
        let out = self.run(args, tape);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("utf8")
    }

    fn trace(&self, tape: &Path) -> Value {
        serde_json::from_str(&self.ok(&["export", "--otel"], tape)).expect("export is JSON")
    }
}

fn at(seconds: u64, by: &str, e: Value) -> Value {
    json!({"t": BASE + seconds * SECOND, "by": by, "e": e})
}

fn plan(seats: &[(&str, &str, &str)]) -> Value {
    let seats: Vec<Value> = seats
        .iter()
        .map(|(name, thread, check)| {
            let mut seat = json!({"name": name, "thread": thread, "task": format!("do {name}")});
            if !check.is_empty() {
                seat["check"] = json!(check);
            }
            seat
        })
        .collect();
    at(
        0,
        "coordinator",
        json!({"plan": {
            "goal": {"title": "Ship the importer", "line": "Read, convert, verify."},
            "threads": [{"id": "core", "title": "Core"}, {"id": "docs", "title": "Docs"}],
            "seats": seats,
        }}),
    )
}

fn offer(seats: &[&str]) -> Value {
    let picks: serde_json::Map<String, Value> = seats
        .iter()
        .map(|seat| ((*seat).to_owned(), json!({"profile": "dev"})))
        .collect();
    at(
        1,
        "coordinator",
        json!({"offer": {
            "profiles": [{"name": "dev", "model": "model-dev", "tools": ["read", "edit", "bash"]}],
            "picks": picks,
        }}),
    )
}

fn confirm(seats: &[&str], budget: Option<u64>) -> Value {
    let cast: serde_json::Map<String, Value> = seats
        .iter()
        .map(|seat| ((*seat).to_owned(), json!("dev")))
        .collect();
    let mut event = json!({"confirm": {"cast": cast}});
    if let Some(budget) = budget {
        event["confirm"]["budget"] = json!(budget);
    }
    at(2, "user", event)
}

fn spawn(seconds: u64, seat: &str, model: &str) -> Value {
    at(
        seconds,
        "coordinator",
        json!({"spawn": {"seat": seat, "profile": "dev", "model": model}}),
    )
}

fn note(seconds: u64, seat: &str, text: &str, tool: Option<&str>) -> Value {
    let mut event = json!({"note": {"text": text}});
    if let Some(tool) = tool {
        event["note"]["tool"] = json!(tool);
    }
    at(seconds, seat, event)
}

fn finished() -> Vec<Value> {
    let mut edit = note(10, "a", "editing it", Some("edit"));
    edit["e"]["note"]["usage"] =
        json!({"input": 1000, "output": 200, "cache_read": 3000, "micros": 12000});
    let mut lead = note(70, "coordinator", "waiting", None);
    lead["e"]["note"]["usage"] = json!({"input": 100, "output": 50, "micros": 2000});
    let failed = at(
        SKEWED_FAIL,
        "b",
        json!({"fail": {
            "error": "compile error: expected `;` | got `}`\nsecond line of the error",
            "usage": {"input": 500, "output": 50, "micros": 5000},
        }}),
    );
    vec![
        plan(&[
            ("a", "core", "make test"),
            ("b", "core", ""),
            ("c", "docs", ""),
            ("d", "docs", ""),
        ]),
        offer(&["a", "b", "c", "d"]),
        confirm(&["a", "b", "c", "d"], Some(5_000_000)),
        spawn(3, "a", "model-x"),
        note(4, "a", "reading the importer", Some("read")),
        edit,
        note(20, "a", "thinking", None),
        at(
            30,
            "a",
            json!({"decide": {"key": "format", "text": "Use CSV first.\nJSON later."}}),
        ),
        at(
            40,
            "a",
            json!({"done": {
                "summary": "Importer written.\nSecond line.",
                "check": {"exit": 0, "ms": 800},
                "usage": {"input": 2000, "output": 400, "cache_read": 5000, "micros": 25000},
            }}),
        ),
        spawn(41, "b", "model-y"),
        note(45, "b", "running tests", Some("bash")),
        at(
            50,
            "b",
            json!({"post": {"to": "coordinator", "body": "stuck"}}),
        ),
        failed,
        spawn(61, "c", "model-x"),
        note(65, "c", "writing docs", Some("edit")),
        lead,
        note(75, "a", "late", Some("grep")),
        at(
            80,
            "coordinator",
            json!({"cancel": {"seat": "d", "reason": "not needed"}}),
        ),
        at(
            90,
            "coordinator",
            json!({"close": {"outcome": "partial: one failed"}}),
        ),
    ]
}

fn live() -> Vec<Value> {
    vec![
        plan(&[("a", "core", "")]),
        offer(&["a"]),
        confirm(&["a"], None),
        spawn(3, "a", "model-x"),
        note(10, "a", "reading", Some("read")),
        note(30, "coordinator", "waiting", None),
    ]
}

fn spans(trace: &Value) -> &Vec<Value> {
    trace["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .expect("spans")
}

fn named<'a>(trace: &'a Value, name: &str) -> &'a Value {
    let found: Vec<&Value> = spans(trace)
        .iter()
        .filter(|span| span["name"] == name)
        .collect();
    assert_eq!(found.len(), 1, "{name}");
    found[0]
}

fn time(span: &Value, field: &str) -> u128 {
    span[field].as_str().expect(field).parse().expect(field)
}

fn begins(span: &Value) -> u64 {
    u64::try_from(time(span, "startTimeUnixNano") / NANOS_PER_MS).expect("ms") - BASE
}

fn ends(span: &Value) -> u64 {
    u64::try_from(time(span, "endTimeUnixNano") / NANOS_PER_MS).expect("ms") - BASE
}

fn attribute<'a>(span: &'a Value, key: &str) -> Option<&'a Value> {
    span["attributes"]
        .as_array()
        .expect("attributes")
        .iter()
        .find(|attribute| attribute["key"] == key)
        .map(|attribute| &attribute["value"])
}

fn row(page: &str, first: &str) -> Vec<String> {
    let prefix = format!("| {first} | ");
    let line = page
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no table row for {first}:\n{page}"));
    line.trim_start_matches("| ")
        .trim_end_matches(" |")
        .split(" | ")
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_report_names_a_failed_seats_error_in_full() {
    let bench = Bench::new("failed");
    let tape = bench.tape("failed", &finished());
    let page = bench.ok(&["report"], &tape);
    let section = page
        .split("## Failed seat: b\n")
        .nth(1)
        .expect("a section for the failed seat")
        .split("\n## ")
        .next()
        .expect("section");
    assert!(
        section.contains("compile error: expected `;` | got `}`\nsecond line of the error\n"),
        "{section}"
    );
    assert!(section.contains("profile `dev` (model-y)"), "{section}");
    assert!(!page.contains("## Failed seat: a"), "{page}");
    assert_eq!(page.matches("## Failed seat").count(), 1, "{page}");
}

#[test]
fn the_report_shows_what_a_reader_looks_for() {
    let bench = Bench::new("page");
    let tape = bench.tape("page", &finished());
    let page = bench.ok(&["report"], &tape);
    assert!(
        page.starts_with("# Ship the importer\n\nRead, convert, verify.\n"),
        "{page}"
    );
    assert!(
        page.contains("- **Outcome:** closed: partial: one failed"),
        "{page}"
    );
    assert!(
        page.contains("- **Phase:** complete: Closed with 1 of 4 seats done"),
        "{page}"
    );
    assert_eq!(row(&page, "Seats done"), ["Seats done", "1 of 4"]);
    assert_eq!(row(&page, "Seats failed"), ["Seats failed", "1"]);
    assert_eq!(row(&page, "Seats cancelled"), ["Seats cancelled", "2"]);
    assert_eq!(row(&page, "Duration"), ["Duration", "1m 30s"]);
    assert_eq!(row(&page, "Posts"), ["Posts", "1"]);
    assert_eq!(row(&page, "Spent"), ["Spent", "$0.03 (coordinator <$0.01)"]);
    assert_eq!(row(&page, "Budget"), ["Budget", "$5.00"]);
    assert_eq!(
        row(&page, "Tokens"),
        ["Tokens", "7.6k in, 500 out (5.0k cached)"]
    );
    assert_eq!(
        row(&page, "core"),
        ["core", "Core", "failed", "1 of 2", "$0.03"]
    );
    assert_eq!(
        row(&page, "a"),
        [
            "a",
            "core",
            "done",
            "dev (model-x)",
            "37s",
            "2",
            "passed in 0.8s",
            "7.0k in, 400 out (5.0k cached)",
            "$0.03",
            "Importer written."
        ]
    );
    assert_eq!(
        row(&page, "b"),
        [
            "b",
            "core",
            "failed",
            "dev (model-y)",
            "9s",
            "1",
            "-",
            "500 in, 50 out",
            "$0.01",
            "compile error: expected `;` \\| got `}`"
        ]
    );
    assert_eq!(
        row(&page, "c")[2..6],
        ["cancelled", "dev (model-x)", "29s", "1"]
    );
    assert_eq!(row(&page, "c")[9], "closed");
    assert_eq!(
        row(&page, "d"),
        [
            "d",
            "docs",
            "cancelled",
            "-",
            "-",
            "-",
            "-",
            "-",
            "-",
            "not needed"
        ]
    );
}

#[test]
fn the_report_lists_decisions_and_the_lines_that_changed_state() {
    let bench = Bench::new("timeline");
    let tape = bench.tape("timeline", &finished());
    let page = bench.ok(&["report"], &tape);
    assert!(
        page.contains("- **format** (a, 08:00): Use CSV first.\n  JSON later.\n"),
        "{page}"
    );
    let timeline = page.split("## Timeline\n\n").nth(1).expect("a timeline");
    let kinds: Vec<&str> = timeline
        .lines()
        .map(|line| line.split(" · ").nth(3).expect("what changed"))
        .collect();
    assert_eq!(
        kinds,
        [
            "plan: 4 seats, 2 threads",
            "offer: 1 profile, 4 picks",
            "confirm: cast 4 seats on dev; budget $5.00",
            "spawn a on dev (model-x)",
            "decide format: Use CSV first.",
            "done: Importer written.",
            "spawn b on dev (model-y)",
            "fail: compile error: expected `;` | got `}`",
            "spawn c on dev (model-x)",
            "cancel d: not needed",
            "close: partial: one failed",
        ]
    );
    assert!(
        timeline.starts_with("- 08:00 · +0s · coordinator · plan"),
        "{timeline}"
    );
    assert!(
        timeline.contains("- 08:01 · +1m 30s · coordinator · close"),
        "{timeline}"
    );
}

#[test]
fn a_report_leaves_out_sections_with_nothing_in_them() {
    let bench = Bench::new("empty");
    let asked = bench.tape(
        "asked",
        &[at(
            0,
            "coordinator",
            json!({"plan": {"goal": {"title": "Only the task"}}}),
        )],
    );
    let page = bench.ok(&["report"], &asked);
    assert!(page.contains("- **Outcome:** still open"), "{page}");
    for heading in ["## Threads", "## Seats", "## Failed seat", "## Decisions"] {
        assert!(!page.contains(heading), "{heading}\n{page}");
    }
    assert!(
        page.contains("## Totals") && page.contains("## Timeline"),
        "{page}"
    );

    let clean = bench.tape(
        "clean",
        &[
            plan(&[("a", "core", "")]),
            offer(&["a"]),
            confirm(&["a"], None),
            spawn(3, "a", "model-x"),
            at(9, "a", json!({"done": {"summary": "built"}})),
            at(10, "coordinator", json!({"close": {}})),
        ],
    );
    let page = bench.ok(&["report"], &clean);
    for heading in ["## Failed seat", "## Decisions"] {
        assert!(!page.contains(heading), "{heading}\n{page}");
    }
    assert!(
        page.contains("## Threads") && page.contains("## Seats"),
        "{page}"
    );
    assert_eq!(row(&page, "Spent")[1], "none reported");
    assert_eq!(row(&page, "Budget")[1], "none");
    assert!(page.contains("- **Outcome:** closed\n"), "{page}");
}

#[test]
fn a_report_on_an_open_swarm_says_so_and_counts_unended_seats() {
    let bench = Bench::new("open");
    let tape = bench.tape("open", &live());
    let page = bench.ok(&["report"], &tape);
    assert!(page.contains("- **Outcome:** still open"), "{page}");
    assert_eq!(row(&page, "Seats not ended"), ["Seats not ended", "1"]);
    assert_eq!(row(&page, "Duration"), ["Duration", "30s so far"]);
    assert_eq!(row(&page, "a")[2], "working");
}

#[test]
fn the_export_is_one_trace_with_a_tree_of_ordered_spans() {
    let bench = Bench::new("tree");
    let tape = bench.tape("tree", &finished());
    let trace = bench.trace(&tape);
    let spans = spans(&trace);
    let names: BTreeSet<&str> = spans
        .iter()
        .map(|span| span["name"].as_str().expect("name"))
        .collect();
    assert_eq!(spans.len(), 8);
    assert_eq!(
        names,
        BTreeSet::from([
            "invoke_workflow",
            "invoke_agent a",
            "invoke_agent b",
            "invoke_agent c",
            "execute_tool read",
            "execute_tool edit",
            "execute_tool bash",
        ])
    );
    let ids: BTreeSet<&str> = spans
        .iter()
        .map(|span| span["spanId"].as_str().expect("spanId"))
        .collect();
    assert_eq!(ids.len(), spans.len());
    let roots: Vec<&Value> = spans
        .iter()
        .filter(|span| span["parentSpanId"] == "")
        .collect();
    assert_eq!(roots.len(), 1);
    for span in spans {
        assert_eq!(span["traceId"].as_str().expect("traceId").len(), TRACE_HEX);
        assert_eq!(span["traceId"], spans[0]["traceId"]);
        assert_eq!(span["spanId"].as_str().expect("spanId").len(), SPAN_HEX);
        assert!(
            span["spanId"]
                .as_str()
                .expect("spanId")
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        );
        assert!(time(span, "startTimeUnixNano") <= time(span, "endTimeUnixNano"));
        if span["parentSpanId"] != "" {
            let parent = spans
                .iter()
                .find(|other| other["spanId"] == span["parentSpanId"])
                .unwrap_or_else(|| panic!("no parent for {}", span["name"]));
            assert!(time(parent, "startTimeUnixNano") <= time(span, "startTimeUnixNano"));
            assert!(time(span, "endTimeUnixNano") <= time(parent, "endTimeUnixNano"));
        }
    }
    let root = named(&trace, "invoke_workflow");
    assert_eq!((begins(root), ends(root)), (0, 90 * SECOND));
    let seat = |name| named(&trace, &format!("invoke_agent {name}"));
    for name in ["a", "b", "c"] {
        assert_eq!(seat(name)["parentSpanId"], root["spanId"]);
    }
    assert_eq!(
        (begins(seat("a")), ends(seat("a"))),
        (3 * SECOND, 40 * SECOND)
    );
    assert_eq!(
        (begins(seat("b")), ends(seat("b"))),
        (41 * SECOND, 50 * SECOND)
    );
    assert_eq!(
        (begins(seat("c")), ends(seat("c"))),
        (61 * SECOND, 90 * SECOND)
    );
}

#[test]
fn a_tool_span_runs_from_its_note_to_the_next_note_or_the_seats_end() {
    let bench = Bench::new("tools");
    let tape = bench.tape("tools", &finished());
    let trace = bench.trace(&tape);
    let a = named(&trace, "invoke_agent a");
    let mut under_a: Vec<(&str, u64, u64)> = spans(&trace)
        .iter()
        .filter(|span| span["parentSpanId"] == a["spanId"])
        .map(|span| {
            (
                span["name"].as_str().expect("name"),
                begins(span),
                ends(span),
            )
        })
        .collect();
    under_a.sort_by_key(|(_, start, _)| *start);
    assert_eq!(
        under_a,
        [
            ("execute_tool read", 4 * SECOND, 10 * SECOND),
            ("execute_tool edit", 10 * SECOND, 20 * SECOND),
        ]
    );
    let bash = named(&trace, "execute_tool bash");
    assert_eq!(
        bash["parentSpanId"],
        named(&trace, "invoke_agent b")["spanId"]
    );
    assert_eq!((begins(bash), ends(bash)), (45 * SECOND, 50 * SECOND));
    assert_eq!(
        attribute(bash, "gen_ai.tool.name"),
        Some(&json!({"stringValue": "bash"}))
    );
    assert_eq!(
        attribute(bash, "gen_ai.operation.name"),
        Some(&json!({"stringValue": "execute_tool"}))
    );
    assert_eq!(
        attribute(bash, "gen_ai.agent.name"),
        Some(&json!({"stringValue": "b"}))
    );
}

#[test]
fn a_failed_seat_has_an_error_status_and_the_others_do_not() {
    let bench = Bench::new("status");
    let tape = bench.tape("status", &finished());
    let trace = bench.trace(&tape);
    let failed = named(&trace, "invoke_agent b");
    assert_eq!(failed["status"]["code"], ERROR_STATUS);
    assert_eq!(
        failed["status"]["message"],
        "compile error: expected `;` | got `}`\nsecond line of the error"
    );
    assert_eq!(
        attribute(failed, "error.type"),
        Some(&json!({"stringValue": "seat_failed"}))
    );
    for other in spans(&trace)
        .iter()
        .filter(|span| span["name"] != "invoke_agent b")
    {
        assert_ne!(other["status"]["code"], ERROR_STATUS, "{}", other["name"]);
    }

    let broken = bench.tape(
        "broken",
        &[
            plan(&[("a", "core", "")]),
            offer(&["a"]),
            confirm(&["a"], None),
            spawn(3, "a", "model-x"),
            at(9, "a", json!({"fail": {"error": "boom"}})),
            at(10, "coordinator", json!({"close": {}})),
        ],
    );
    let trace = bench.trace(&broken);
    assert_eq!(
        named(&trace, "invoke_workflow")["status"]["code"],
        ERROR_STATUS
    );
}

#[test]
fn the_export_uses_the_genai_names_and_keeps_its_own_under_swarm() {
    let bench = Bench::new("names");
    let tape = bench.tape("names", &finished());
    let trace = bench.trace(&tape);
    let a = named(&trace, "invoke_agent a");
    let text = |value: &str| Some(json!({"stringValue": value}));
    let number = |value: &str| Some(json!({"intValue": value}));
    assert_eq!(
        attribute(a, "gen_ai.operation.name"),
        text("invoke_agent").as_ref()
    );
    assert_eq!(attribute(a, "gen_ai.agent.name"), text("a").as_ref());
    assert_eq!(
        attribute(a, "gen_ai.request.model"),
        text("model-x").as_ref()
    );
    assert_eq!(
        attribute(a, "gen_ai.usage.input_tokens"),
        number("7000").as_ref()
    );
    assert_eq!(
        attribute(a, "gen_ai.usage.output_tokens"),
        number("400").as_ref()
    );
    assert_eq!(
        attribute(a, "gen_ai.usage.cache_read.input_tokens"),
        number("5000").as_ref()
    );
    assert_eq!(attribute(a, "swarm.thread"), text("core").as_ref());
    assert_eq!(attribute(a, "swarm.profile"), text("dev").as_ref());
    assert_eq!(attribute(a, "swarm.stage"), text("done").as_ref());
    assert_eq!(attribute(a, "swarm.tool_calls"), number("2").as_ref());
    assert_eq!(attribute(a, "swarm.check.exit"), number("0").as_ref());
    assert_eq!(
        attribute(a, "swarm.cost.usd"),
        Some(&json!({"doubleValue": 0.025}))
    );
    let root = named(&trace, "invoke_workflow");
    assert_eq!(
        attribute(root, "gen_ai.operation.name"),
        text("invoke_workflow").as_ref()
    );
    assert_eq!(
        attribute(root, "swarm.goal"),
        text("Ship the importer").as_ref()
    );
    assert_eq!(
        attribute(root, "swarm.budget.usd"),
        Some(&json!({"doubleValue": 5.0}))
    );
    for span in spans(&trace) {
        for attribute in span["attributes"].as_array().expect("attributes") {
            let key = attribute["key"].as_str().expect("key");
            assert!(
                key.starts_with("gen_ai.") || key.starts_with("swarm.") || key == "error.type",
                "{key}"
            );
        }
    }
    let scope = &trace["resourceSpans"][0]["scopeSpans"][0];
    assert_eq!(
        scope["schemaUrl"],
        "https://opentelemetry.io/schemas/semconv-genai-dev/0.1.0-dev"
    );
    assert_eq!(
        scope["scope"]["attributes"][0],
        json!({"key": "swarm.semconv.genai.version", "value": {"stringValue": "0.1.0"}})
    );
}

#[test]
fn an_open_swarm_ends_its_spans_at_the_last_line() {
    let bench = Bench::new("live");
    let tape = bench.tape("live", &live());
    let trace = bench.trace(&tape);
    let root = named(&trace, "invoke_workflow");
    assert_eq!((begins(root), ends(root)), (0, 30 * SECOND));
    let seat = named(&trace, "invoke_agent a");
    assert_eq!((begins(seat), ends(seat)), (3 * SECOND, 30 * SECOND));
    let tool = named(&trace, "execute_tool read");
    assert_eq!((begins(tool), ends(tool)), (10 * SECOND, 30 * SECOND));
    assert_eq!(
        attribute(root, "swarm.open"),
        Some(&json!({"boolValue": true}))
    );
}

#[test]
fn the_same_tape_always_gives_the_same_trace() {
    let bench = Bench::new("same");
    let tape = bench.tape("same", &finished());
    let first = bench.ok(&["export", "--otel"], &tape);
    assert_eq!(first, bench.ok(&["export", "--otel"], &tape));
    let copy = bench.home.join("copy.jsonl");
    std::fs::copy(&tape, &copy).expect("copy");
    assert_eq!(first, bench.ok(&["export", "--otel"], &copy));
}

#[test]
fn a_growing_tape_keeps_the_ids_of_what_it_already_exported() {
    let bench = Bench::new("grow");
    let tape = bench.tape("grow", &live());
    let before = bench.trace(&tape);
    bench.append(&tape, &note(40, "coordinator", "still waiting", None));
    let after = bench.trace(&tape);
    assert_ne!(before, after);
    assert_eq!(spans(&before).len(), spans(&after).len());
    for (old, new) in spans(&before).iter().zip(spans(&after)) {
        assert_eq!(old["traceId"], new["traceId"]);
        assert_eq!(old["spanId"], new["spanId"]);
        assert_eq!(old["parentSpanId"], new["parentSpanId"]);
    }
    assert_eq!(ends(named(&after, "invoke_workflow")), 40 * SECOND);
}

#[test]
fn export_without_a_format_says_which_exist_and_fails() {
    let bench = Bench::new("format");
    let tape = bench.tape("format", &live());
    let out = bench.run(&["export"], &tape);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--otel"));
}

#[test]
fn a_tape_with_no_swarm_has_nothing_to_report_or_export() {
    let bench = Bench::new("none");
    let tape = bench.tape("none", &[note(1, "a", "nobody planned this", None)]);
    for args in [&["report"][..], &["export", "--otel"][..]] {
        let out = bench.run(args, &tape);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("no swarm"),
            "{args:?}"
        );
    }
}
