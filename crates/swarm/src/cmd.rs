use std::collections::BTreeMap;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use swarm_tape::{
    Actor, Decision, Event, Goal, Line, Offer, Pick, Plan, Profile, Reel, SeatView, Swarm, Usage,
    Verdict,
};

use crate::store::{self, Follow};
use crate::{brief, check, history, profiles, resume, text};

pub const REJECTED: u8 = 2;
pub const TIMED_OUT: u8 = 3;
pub const CHECK_FAILED: u8 = 4;

pub const HELP: &str = "swarm: one tape, folded.

  swarm ui [--demo] [--still]             the panel (in Tern); text elsewhere. --still: no motion
  swarm status [--json]                   the swarm as the tape has it
  swarm path                              the tape this directory points at
  swarm report                            one Markdown page about the swarm, open or closed
  swarm export --otel                     the tape as an OTLP/JSON trace on stdout

coordinator
  swarm plan [--new] < plan.json          goal, threads and seats; --new opens a tape (at --tape when given)
  swarm plan --new --goal TEXT            the task alone, ahead of its plan; the next plan --new fills that tape
  swarm profiles [--json]                 agent profiles found on this machine
  swarm offer < offer.json                a recommended profile per seat, with the reason;
                                          each profile gets its typical cost from past tapes
  swarm wait --for cast|settled|closed|budget
                                          block until the tape says so [--timeout SECONDS]
  swarm wait --for ready SEAT             block until SEAT can start: it is cast and every seat
                                          it is after is done; exit 2 if one of them never will be
  swarm spawn SEAT PROFILE [MODEL]        claim a seat; exit 0 only if the tape accepted it
  swarm post FROM TO BODY | -             a message on the board; - reads the body from stdin
  swarm decide FROM KEY TEXT | -          a decision every seat follows; the latest per KEY stands
  swarm decisions [--json]                the decisions so far
  swarm brief SEAT                        the standing part of a seat's brief, as Markdown
  swarm resume                            what a coordinator needs to take over an open swarm
  swarm cancel SEAT [REASON]              stop a seat
  swarm close [OUTCOME]                   end the swarm

a seat
  swarm note SEAT TEXT [--tool NAME] [--usage JSON]
                                          what it is doing now, and with which tool; never read
                                          back. SEAT may be coordinator, with its own usage
  swarm check SEAT [--timeout SECONDS]    run the seat's check in this directory; 0 pass, 4 fail
  swarm done SEAT [SUMMARY | -] [--usage JSON] [--timeout SECONDS]
                                          its result; a seat with a check ends only if it passes
  swarm fail SEAT [ERROR | -] [--usage JSON]
                                          its error

the user
  swarm confirm --all | SEAT=PROFILE... [--budget USD]
                                          seal the cast; refused in an agent's shell
  swarm confirm --budget USD              set only the budget; 0 lifts it

every command takes --tape PATH; without it $SWARM_TAPE, then this directory's tape.
words after -- are never read as flags.
--usage takes the tape's own shape: '{\"input\":1200,\"output\":300,\"micros\":4100}', a running
total for that seat; micros are millionths of a dollar. --budget takes dollars: 2.50.
exit: 0 the tape accepted the line, 1 the command could not run, 2 the tape rejected the
line (or the swarm closed while waiting), 3 timed out, 4 the seat's check failed. note
always exits 0 once written.
";

const WAIT_SECONDS: u64 = 600;
const CHECK_SECONDS: u64 = 600;
const MILLIS: u64 = 1000;
const WAITS: [&str; 5] = ["cast", "settled", "closed", "budget", "ready"];
const READY: &str = "ready";
const CHECK_TOOL: &str = "check";
const CHECKING: &str = "Running the check";
const USAGE_SHAPE: &str =
    r#"{"input":1200,"output":300,"cache_read":0,"cache_write":0,"micros":4100}"#;
const AGENT_MARKS: [&str; 7] = [
    "AGENT",
    "AI_AGENT",
    "CLAUDECODE",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "OPENCODE",
];

#[derive(Default)]
pub struct Args {
    pub command: String,
    pub rest: Vec<String>,
    pub flags: BTreeMap<String, String>,
}

impl Args {
    pub fn parse(raw: impl Iterator<Item = String>) -> Self {
        const VALUED: [&str; 9] = [
            "tape", "by", "for", "timeout", "stall", "goal", "tool", "usage", "budget",
        ];
        let mut args = Self::default();
        let mut raw = raw.peekable();
        let mut literal = false;
        while let Some(arg) = raw.next() {
            match arg.strip_prefix("--") {
                Some("") if !literal => literal = true,
                Some(flag) if !literal => {
                    let value = if VALUED.contains(&flag) {
                        raw.next().unwrap_or_default()
                    } else {
                        String::new()
                    };
                    args.flags.insert(flag.to_owned(), value);
                }
                _ if args.command.is_empty() => args.command = arg,
                _ => args.rest.push(arg),
            }
        }
        args
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.contains_key(flag)
    }

    pub fn flag(&self, flag: &str) -> Option<&str> {
        self.flags.get(flag).map(String::as_str)
    }

    pub fn stall(&self) -> u64 {
        self.flag("stall")
            .and_then(|secs| secs.parse::<u64>().ok())
            .map_or(text::STALL_AFTER, |secs| secs * MILLIS)
    }

    fn timeout(&self, default: u64) -> Result<Duration, String> {
        match self.flag("timeout") {
            None => Ok(Duration::from_secs(default)),
            Some(secs) => secs
                .parse()
                .map(Duration::from_secs)
                .map_err(|_| format!("--timeout takes whole seconds, not `{secs}`")),
        }
    }

    fn usage(&self) -> Result<Option<Usage>, String> {
        self.flag("usage")
            .map(|json| {
                serde_json::from_str(json).map_err(|error| {
                    format!("--usage takes JSON shaped like {USAGE_SHAPE}, every number optional: {error}")
                })
            })
            .transpose()
    }

    fn budget(&self) -> Result<Option<u64>, String> {
        self.flag("budget")
            .map(|usd| {
                text::dollars(usd)
                    .ok_or_else(|| format!("--budget takes dollars like 2.50, not `{usd}`"))
            })
            .transpose()
    }
}

type Outcome = Result<ExitCode, String>;

fn fault(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn tape(args: &Args) -> Result<PathBuf, String> {
    store::resolve(args.flag("tape"))
        .ok_or_else(|| "no tape here: `swarm plan --new < plan.json` opens one".to_owned())
}

fn stdin() -> Result<String, String> {
    let mut text = String::new();
    if !io::stdin().is_terminal() {
        io::stdin().read_to_string(&mut text).map_err(fault)?;
    }
    Ok(text)
}

fn words(args: &Args, from: usize) -> Result<String, String> {
    match args.rest.get(from..) {
        Some([dash]) if dash == "-" => stdin(),
        Some(words) => Ok(words.join(" ")),
        None => Ok(String::new()),
    }
}

fn need<'a>(args: &'a Args, at: usize, what: &str) -> Result<&'a str, String> {
    args.rest
        .get(at)
        .map(String::as_str)
        .ok_or_else(|| format!("missing {what}; see `swarm help`"))
}

struct Claimed {
    reel: Reel,
    verdict: Verdict,
}

impl Claimed {
    fn code(&self) -> ExitCode {
        match self.verdict {
            Verdict::Applied => ExitCode::SUCCESS,
            Verdict::Rejected(_) | Verdict::Garbled => ExitCode::from(REJECTED),
        }
    }
}

fn claim(args: &Args, by: Actor, e: Event) -> Result<Claimed, String> {
    let tape = tape(args)?;
    let line = Line {
        t: store::now(),
        by,
        e,
    };
    let (reel, verdict) = store::claim(&tape, &line).map_err(fault)?;
    match verdict {
        Verdict::Applied => {}
        Verdict::Rejected(why) => eprintln!("rejected: {why}"),
        Verdict::Garbled => eprintln!("rejected: the line did not reach the tape whole"),
    }
    Ok(Claimed { reel, verdict })
}

fn leader(args: &Args) -> Actor {
    match args.flag("by") {
        Some(swarm_tape::USER) => Actor::User,
        _ => Actor::Coordinator,
    }
}

fn awaits_its_plan(tape: &Path) -> bool {
    store::load(tape)
        .is_ok_and(|reel| matches!(reel.live(), Swarm::Open(_)) && reel.live().tally().seats == 0)
}

fn plan(args: &Args) -> Outcome {
    let plan = match args.flag("goal") {
        Some(_) if !args.has("new") => {
            return Err("--goal opens a tape on the task alone: use it with --new".to_owned());
        }
        Some(title) => Plan {
            goal: Goal {
                title: title.to_owned(),
                line: String::new(),
            },
            threads: Vec::new(),
            seats: Vec::new(),
        },
        None => serde_json::from_str(&stdin()?).map_err(|error| format!("plan: {error}"))?,
    };
    plan.check().map_err(fault)?;
    let fills = store::resolve(args.flag("tape")).is_some_and(|tape| {
        !args.has("new") || (args.flag("tape").is_none() && awaits_its_plan(&tape))
    });
    if !fills {
        let title = plan.goal.title.clone();
        let line = Line {
            t: store::now(),
            by: Actor::Coordinator,
            e: Event::Plan(plan),
        };
        if let Err(why) = Swarm::Empty.apply(&line) {
            eprintln!("rejected: {why}");
            return Ok(ExitCode::from(REJECTED));
        }
        let tape = store::create(&title, args.flag("tape")).map_err(fault)?;
        store::append(&tape, &line).map_err(fault)?;
        println!("{}", tape.display());
        return Ok(ExitCode::SUCCESS);
    }
    let claimed = claim(args, Actor::Coordinator, Event::Plan(plan))?;
    println!("{}", tape(args)?.display());
    Ok(claimed.code())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferInput {
    #[serde(default)]
    profiles: Vec<Profile>,
    picks: BTreeMap<String, Pick>,
}

fn roster(extra: Vec<Profile>) -> Vec<Profile> {
    let mut all = extra;
    let cwd = std::env::current_dir().unwrap_or_default();
    for found in profiles::discover(&cwd) {
        if !all.iter().any(|known| known.name == found.name) {
            all.push(found);
        }
    }
    all
}

fn offer(args: &Args) -> Outcome {
    let input: OfferInput =
        serde_json::from_str(&stdin()?).map_err(|error| format!("offer: {error}"))?;
    let mut profiles = roster(input.profiles);
    history::fill(&mut profiles);
    let offer = Offer {
        profiles,
        picks: input.picks,
    };
    Ok(claim(args, Actor::Coordinator, Event::Offer(offer))?.code())
}

fn confirm(args: &Args) -> Outcome {
    if let Some(mark) = AGENT_MARKS
        .into_iter()
        .find(|mark| std::env::var_os(mark).is_some_and(|value| !value.is_empty()))
    {
        eprintln!(
            "rejected: only the user confirms the cast, with Enter in the Swarm panel or `swarm confirm` in a terminal of their own. This shell belongs to an agent ({mark} is set). Run `swarm wait --for cast` and wait."
        );
        return Ok(ExitCode::from(REJECTED));
    }
    let cast: BTreeMap<String, String> = if args.has("all") {
        let reel = store::load(&tape(args)?).map_err(fault)?;
        let Swarm::Open(open) = reel.live() else {
            return Err("no open swarm".to_owned());
        };
        open.seats
            .iter()
            .filter(|seat| !seat.life.started())
            .filter_map(|seat| Some((seat.name.clone(), seat.pick.as_ref()?.profile.clone())))
            .filter(|(_, profile)| open.profiles.iter().any(|known| &known.name == profile))
            .collect()
    } else {
        args.rest
            .iter()
            .map(|pair| {
                pair.split_once('=')
                    .map(|(seat, profile)| (seat.to_owned(), profile.to_owned()))
                    .ok_or_else(|| format!("{pair}: write SEAT=PROFILE"))
            })
            .collect::<Result<_, _>>()?
    };
    let budget = args.budget()?;
    Ok(claim(args, Actor::User, Event::Confirm { cast, budget })?.code())
}

fn cast_lines(swarm: &Swarm) -> String {
    swarm
        .seats()
        .filter_map(|seat| Some(format!("{}\t{}\n", seat.name(), seat.profile()?)))
        .collect()
}

fn never_ready(swarm: &Swarm, name: &str) -> Option<String> {
    let Some(seat) = swarm.seat(name) else {
        return Some(format!("no seat `{name}` in the plan"));
    };
    if !seat.stage().waits() {
        return Some(format!("`{name}` has already started"));
    }
    swarm.held(seat).then(|| {
        format!(
            "{} ended without finishing, so `{name}` cannot start: send a plan without it in `after`, or cancel `{name}`",
            text::held_by(swarm, seat)
        )
    })
}

fn wait(args: &Args) -> Outcome {
    let tape = tape(args)?;
    let goal = args.flag("for").unwrap_or(WAITS[0]);
    if !WAITS.contains(&goal) {
        return Err(format!("wait --for takes {}", WAITS.join(", ")));
    }
    let seat = match goal {
        READY => Some(need(args, 0, "SEAT")?),
        _ => None,
    };
    let reached = |swarm: &Swarm| {
        let tally = swarm.tally();
        match (goal, swarm) {
            ("closed", Swarm::Closed(_)) => true,
            ("cast", Swarm::Open(_)) => tally.seats > 0 && tally.planned == 0,
            ("settled", Swarm::Open(_)) => tally.seats > 0 && tally.ended() == tally.seats,
            ("budget", Swarm::Open(_)) => !swarm.broke(),
            (READY, Swarm::Open(_)) => seat
                .and_then(|name| swarm.seat(name))
                .is_some_and(|seat| swarm.ready(seat)),
            _ => false,
        }
    };
    let until = Instant::now() + args.timeout(WAIT_SECONDS)?;
    let mut follow = Follow::open(&tape).map_err(fault)?;
    let mut reel = Reel::default();
    loop {
        follow.read(&mut reel).map_err(fault)?;
        if reached(reel.live()) {
            print!("{}", cast_lines(reel.live()));
            return Ok(ExitCode::SUCCESS);
        }
        if matches!(reel.live(), Swarm::Closed(_)) {
            eprintln!("the swarm closed before {goal}");
            return Ok(ExitCode::from(REJECTED));
        }
        if let Some(never) = seat.and_then(|name| never_ready(reel.live(), name)) {
            eprintln!("{never}");
            return Ok(ExitCode::from(REJECTED));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            eprintln!("timed out waiting for {goal}");
            return Ok(ExitCode::from(TIMED_OUT));
        }
        follow.wait(left);
    }
}

fn usage_json(usage: Usage) -> Value {
    json!({
        "input": usage.input, "output": usage.output,
        "cache_read": usage.cache_read, "cache_write": usage.cache_write,
        "micros": usage.micros,
    })
}

fn decisions_json(decisions: &[Decision]) -> Value {
    Value::Array(
        decisions
            .iter()
            .map(|decision| {
                json!({"key": decision.key, "by": decision.by.as_str(), "text": decision.text})
            })
            .collect(),
    )
}

fn seat_json(swarm: &Swarm, seat: SeatView<'_>, now: u64, limit: u64) -> Value {
    json!({
        "name": seat.name(), "thread": seat.thread(), "task": seat.task(),
        "stage": text::stage_word(seat.stage()), "needs": seat.needs(),
        "offered": seat.pick().map(|pick| &pick.profile),
        "profile": seat.profile(),
        "model": seat.run().map(|run| &run.model),
        "doing": seat.doing(),
        "quiet": seat.quiet(now, limit),
        "after": seat.after(),
        "waits": swarm.waits(seat).collect::<Vec<_>>(),
        "held": swarm.held(seat),
        "ready": swarm.ready(seat),
        "owns": seat.owns(),
        "check": seat.check(),
        "checked": seat.checked().map(|checked| json!({"exit": checked.exit, "ms": checked.ms})),
        "usage": usage_json(seat.usage()),
    })
}

fn snapshot(swarm: &Swarm, now: u64, limit: u64) -> Value {
    let tally = swarm.tally();
    json!({
        "open": matches!(swarm, Swarm::Open(_)),
        "phase": text::phase_word(swarm.phase(now, limit)),
        "goal": swarm.goal(),
        "posts": swarm.posts(),
        "outcome": swarm.outcome(),
        "budget": swarm.budget(),
        "spent": swarm.spent(),
        "broke": swarm.broke(),
        "lead": usage_json(swarm.lead()),
        "decisions": decisions_json(swarm.decisions()),
        "tally": {
            "seats": tally.seats, "planned": tally.planned, "cast": tally.cast,
            "spawning": tally.spawning, "active": tally.active, "done": tally.done,
            "failed": tally.failed, "cancelled": tally.cancelled,
        },
        "threads": swarm.rolls().iter().map(|roll| json!({
            "id": roll.thread.id, "title": roll.thread.title,
            "state": text::thread_word(roll.state),
            "done": roll.tally.done, "seats": roll.tally.seats,
        })).collect::<Vec<_>>(),
        "seats": swarm.seats().map(|seat| seat_json(swarm, seat, now, limit)).collect::<Vec<_>>(),
        "profiles": swarm.profiles(),
    })
}

fn status(args: &Args) -> Outcome {
    let reel = match store::resolve(args.flag("tape")) {
        Some(tape) => store::load(&tape).map_err(fault)?,
        None => Reel::default(),
    };
    let now = store::now();
    if args.has("json") {
        println!("{}", snapshot(reel.live(), now, args.stall()));
    } else {
        print!("{}", text::status(reel.live(), now, args.stall()));
    }
    Ok(ExitCode::SUCCESS)
}

fn list_profiles(args: &Args) -> Outcome {
    let found = roster(Vec::new());
    if args.has("json") {
        println!("{}", serde_json::to_string(&found).map_err(fault)?);
        return Ok(ExitCode::SUCCESS);
    }
    for profile in found {
        let tools = profile
            .tools
            .as_ref()
            .map_or_else(|| "every tool".to_owned(), |tools| tools.join(", "));
        println!(
            "{}\n  model  {}\n  tools  {tools}\n  {}\n",
            profile.name, profile.model, profile.about
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn note(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let line = Line {
        t: store::now(),
        by: Actor::from(seat),
        e: Event::Note {
            text: words(args, 1)?.trim().to_owned(),
            tool: args.flag("tool").map(str::to_owned),
            usage: args.usage()?,
        },
    };
    store::append(&tape(args)?, &line).map_err(fault)?;
    Ok(ExitCode::SUCCESS)
}

fn spawn(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let event = Event::Spawn {
        seat: seat.to_owned(),
        profile: need(args, 1, "PROFILE")?.to_owned(),
        model: args.rest.get(2).cloned().unwrap_or_default(),
    };
    let claimed = claim(args, Actor::Coordinator, event)?;
    if let Verdict::Rejected(why) = claimed.verdict
        && let Some(more) = text::refusal(claimed.reel.live(), seat, why)
    {
        eprint!("{more}");
    }
    Ok(claimed.code())
}

fn noted(tape: &Path, seat: &str, text: String, tool: Option<&str>) {
    let line = Line {
        t: store::now(),
        by: Actor::from(seat),
        e: Event::Note {
            text,
            tool: tool.map(str::to_owned),
            usage: None,
        },
    };
    let _ = store::append(tape, &line);
}

fn checked(tape: &Path, seat: &str, command: &str, limit: Duration) -> Result<check::Ran, String> {
    noted(tape, seat, CHECKING.to_owned(), Some(CHECK_TOOL));
    let ran = check::run(command, seat, limit).map_err(fault)?;
    let outcome = if ran.passed() {
        "passed".to_owned()
    } else {
        format!("failed (exit {})", ran.exit)
    };
    noted(
        tape,
        seat,
        format!("check {outcome} in {}", text::seconds(ran.ms)),
        None,
    );
    Ok(ran)
}

fn check(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let limit = args.timeout(CHECK_SECONDS)?;
    let tape = tape(args)?;
    let reel = store::load(&tape).map_err(fault)?;
    let view = reel
        .live()
        .seat(seat)
        .ok_or_else(|| format!("no such seat `{seat}`"))?;
    if view.check().is_empty() {
        println!("{seat} has no check");
        return Ok(ExitCode::SUCCESS);
    }
    let ran = if view.stage().live() {
        checked(&tape, seat, view.check(), limit)?
    } else {
        check::run(view.check(), seat, limit).map_err(fault)?
    };
    if ran.passed() {
        println!("check passed in {}", text::seconds(ran.ms));
        return Ok(ExitCode::SUCCESS);
    }
    eprintln!(
        "check failed (exit {}) in {}",
        ran.exit,
        text::seconds(ran.ms)
    );
    Ok(ExitCode::from(CHECK_FAILED))
}

fn done(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let summary = words(args, 1)?.trim().to_owned();
    let usage = args.usage()?;
    let limit = args.timeout(CHECK_SECONDS)?;
    let tape = tape(args)?;
    let reel = store::load(&tape).map_err(fault)?;
    let command = reel
        .live()
        .seat(seat)
        .filter(|view| view.stage().live())
        .map(SeatView::check)
        .unwrap_or_default();
    let mut proof = None;
    if !command.is_empty() {
        let ran = checked(&tape, seat, command, limit)?;
        if !ran.passed() {
            eprintln!("check failed (exit {})", ran.exit);
            if !ran.tail.is_empty() {
                eprintln!("{}", ran.tail);
            }
            return Ok(ExitCode::from(CHECK_FAILED));
        }
        proof = Some(ran.proof());
    }
    let event = Event::Done {
        summary,
        check: proof,
        usage,
    };
    Ok(claim(args, Actor::from(seat), event)?.code())
}

fn fail(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let event = Event::Fail {
        error: words(args, 1)?.trim().to_owned(),
        usage: args.usage()?,
    };
    Ok(claim(args, Actor::from(seat), event)?.code())
}

fn decide(args: &Args) -> Outcome {
    let by = Actor::from(need(args, 0, "FROM")?);
    let event = Event::Decide {
        key: need(args, 1, "KEY")?.to_owned(),
        text: words(args, 2)?.trim().to_owned(),
    };
    Ok(claim(args, by, event)?.code())
}

fn decisions(args: &Args) -> Outcome {
    let reel = store::load(&tape(args)?).map_err(fault)?;
    let decisions = reel.live().decisions();
    if args.has("json") {
        println!("{}", decisions_json(decisions));
    } else {
        print!("{}", text::decisions(decisions));
    }
    Ok(ExitCode::SUCCESS)
}

fn brief(args: &Args) -> Outcome {
    let seat = need(args, 0, "SEAT")?;
    let reel = store::load(&tape(args)?).map_err(fault)?;
    let page = brief::page(reel.live(), seat).ok_or_else(|| format!("no such seat `{seat}`"))?;
    print!("{page}");
    Ok(ExitCode::SUCCESS)
}

fn resume(args: &Args) -> Outcome {
    let reel = match store::resolve(args.flag("tape")) {
        Some(tape) => store::load(&tape).map_err(fault)?,
        None => Reel::default(),
    };
    match reel.live() {
        Swarm::Open(_) => {
            print!("{}", resume::page(&reel, store::now(), args.stall()));
            Ok(ExitCode::SUCCESS)
        }
        Swarm::Empty => {
            eprintln!("no swarm is open here: `swarm plan --new` opens one");
            Ok(ExitCode::from(REJECTED))
        }
        Swarm::Closed(_) => {
            eprintln!("the swarm on this tape is closed: `swarm plan --new` opens another");
            Ok(ExitCode::from(REJECTED))
        }
    }
}

pub fn run(args: &Args) -> Outcome {
    let seat = |at| need(args, at, "SEAT").map(str::to_owned);
    let body = |from| words(args, from).map(|text| text.trim().to_owned());
    Ok(match args.command.as_str() {
        "plan" => plan(args)?,
        "offer" => offer(args)?,
        "confirm" => confirm(args)?,
        "wait" => wait(args)?,
        "status" => status(args)?,
        "profiles" => list_profiles(args)?,
        "note" => note(args)?,
        "spawn" => spawn(args)?,
        "check" => check(args)?,
        "done" => done(args)?,
        "fail" => fail(args)?,
        "decide" => decide(args)?,
        "decisions" => decisions(args)?,
        "brief" => brief(args)?,
        "resume" => resume(args)?,
        "ui" => crate::ui::run(args)?,
        "report" => crate::report::run(args)?,
        "export" => crate::otel::run(args)?,
        "bench" => crate::bench::run(args.has("frames"))?,
        "demo" => {
            use std::io::Write;
            io::stdout()
                .write_all(&crate::ui::demo_bytes())
                .map_err(fault)?;
            ExitCode::SUCCESS
        }
        "path" => {
            println!("{}", tape(args)?.display());
            ExitCode::SUCCESS
        }
        "post" => {
            let event = Event::Post {
                to: Actor::from(need(args, 1, "TO")?),
                body: body(2)?,
            };
            claim(args, Actor::from(need(args, 0, "FROM")?), event)?.code()
        }
        "cancel" => {
            let event = Event::Cancel {
                seat: seat(0)?,
                reason: args.rest.get(1..).unwrap_or_default().join(" "),
            };
            claim(args, leader(args), event)?.code()
        }
        "close" => {
            let event = Event::Close {
                outcome: args.rest.join(" "),
            };
            claim(args, leader(args), event)?.code()
        }
        "" | "help" => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        other => return Err(format!("unknown command `{other}`; see `swarm help`")),
    })
}
