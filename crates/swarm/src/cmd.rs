use std::collections::BTreeMap;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use swarm_tape::{Actor, Event, Goal, Line, Offer, Pick, Plan, Profile, Reel, Swarm, Verdict};

use crate::store::{self, Follow};
use crate::{profiles, text};

pub const REJECTED: u8 = 2;
pub const TIMED_OUT: u8 = 3;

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
  swarm offer < offer.json                a recommended profile per seat, with the reason
  swarm wait --for cast|settled|closed    block until the tape says so [--timeout SECONDS]
  swarm spawn SEAT PROFILE [MODEL]        claim a seat; exit 0 only if the tape accepted it
  swarm post FROM TO BODY | -             a message on the board; - reads the body from stdin
  swarm cancel SEAT [REASON]              stop a seat
  swarm close [OUTCOME]                   end the swarm

a seat
  swarm note SEAT TEXT [--tool NAME]      what it is doing now, and with which tool; never read back
  swarm done SEAT [SUMMARY | -]           its result
  swarm fail SEAT [ERROR | -]             its error

the user
  swarm confirm --all | SEAT=PROFILE...   seal the cast; refused in an agent's shell

every command takes --tape PATH; without it $SWARM_TAPE, then this directory's tape.
words after -- are never read as flags.
exit: 0 the tape accepted the line, 1 the command could not run, 2 the tape rejected the
line (or the swarm closed while waiting), 3 timed out. note always exits 0 once written.
";

const WAIT_SECONDS: u64 = 600;
const MILLIS: u64 = 1000;
const WAITS: [&str; 3] = ["cast", "settled", "closed"];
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
        const VALUED: [&str; 7] = ["tape", "by", "for", "timeout", "stall", "goal", "tool"];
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
}

type Outcome = Result<ExitCode, String>;

fn fault(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn tape(args: &Args) -> Result<PathBuf, String> {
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

fn claim(args: &Args, by: Actor, e: Event) -> Result<(Reel, ExitCode), String> {
    let tape = tape(args)?;
    let line = Line {
        t: store::now(),
        by,
        e,
    };
    let (reel, verdict) = store::claim(&tape, &line).map_err(fault)?;
    Ok(match verdict {
        Verdict::Applied => (reel, ExitCode::SUCCESS),
        Verdict::Rejected(why) => {
            eprintln!("rejected: {why}");
            (reel, ExitCode::from(REJECTED))
        }
        Verdict::Garbled => (reel, ExitCode::from(REJECTED)),
    })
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
        let tape = store::create(&plan.goal.title, args.flag("tape")).map_err(fault)?;
        let line = Line {
            t: store::now(),
            by: Actor::Coordinator,
            e: Event::Plan(plan),
        };
        store::append(&tape, &line).map_err(fault)?;
        println!("{}", tape.display());
        return Ok(ExitCode::SUCCESS);
    }
    let (_, code) = claim(args, Actor::Coordinator, Event::Plan(plan))?;
    println!("{}", tape(args)?.display());
    Ok(code)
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
    let offer = Offer {
        profiles: roster(input.profiles),
        picks: input.picks,
    };
    Ok(claim(args, Actor::Coordinator, Event::Offer(offer))?.1)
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
    Ok(claim(args, Actor::User, Event::Confirm { cast, budget: None })?.1)
}

fn cast_lines(swarm: &Swarm) -> String {
    swarm
        .seats()
        .filter_map(|seat| Some(format!("{}\t{}\n", seat.name(), seat.profile()?)))
        .collect()
}

fn wait(args: &Args) -> Outcome {
    let tape = tape(args)?;
    let goal = args.flag("for").unwrap_or(WAITS[0]);
    if !WAITS.contains(&goal) {
        return Err(format!("wait --for takes {}", WAITS.join(", ")));
    }
    let reached = |swarm: &Swarm| {
        let tally = swarm.tally();
        match (goal, swarm) {
            ("closed", Swarm::Closed(_)) => true,
            ("cast", Swarm::Open(_)) => tally.seats > 0 && tally.planned == 0,
            ("settled", Swarm::Open(_)) => tally.seats > 0 && tally.ended() == tally.seats,
            _ => false,
        }
    };
    let secs = args
        .flag("timeout")
        .and_then(|secs| secs.parse::<u64>().ok())
        .unwrap_or(WAIT_SECONDS);
    let until = Instant::now() + Duration::from_secs(secs);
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
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            eprintln!("timed out waiting for {goal}");
            return Ok(ExitCode::from(TIMED_OUT));
        }
        follow.wait(left);
    }
}

fn snapshot(swarm: &Swarm, now: u64, limit: u64) -> Value {
    let tally = swarm.tally();
    json!({
        "open": matches!(swarm, Swarm::Open(_)),
        "phase": text::phase_word(swarm.phase(now, limit)),
        "goal": swarm.goal(),
        "posts": swarm.posts(),
        "outcome": swarm.outcome(),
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
        "seats": swarm.seats().map(|seat| json!({
            "name": seat.name(), "thread": seat.thread(), "task": seat.task(),
            "stage": text::stage_word(seat.stage()), "needs": seat.needs(),
            "offered": seat.pick().map(|pick| &pick.profile),
            "profile": seat.profile(),
            "model": seat.run().map(|run| &run.model),
            "doing": seat.doing(),
            "quiet": seat.quiet(now, limit),
        })).collect::<Vec<_>>(),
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
            usage: None,
        },
    };
    store::append(&tape(args)?, &line).map_err(fault)?;
    Ok(ExitCode::SUCCESS)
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
        "spawn" => {
            let event = Event::Spawn {
                seat: seat(0)?,
                profile: need(args, 1, "PROFILE")?.to_owned(),
                model: args.rest.get(2).cloned().unwrap_or_default(),
            };
            claim(args, Actor::Coordinator, event)?.1
        }
        "post" => {
            let event = Event::Post {
                to: Actor::from(need(args, 1, "TO")?),
                body: body(2)?,
            };
            claim(args, Actor::from(need(args, 0, "FROM")?), event)?.1
        }
        "done" => {
            claim(
                args,
                Actor::from(seat(0)?),
                Event::Done {
                    summary: body(1)?,
                    check: None,
                    usage: None,
                },
            )?
            .1
        }
        "fail" => {
            let event = Event::Fail {
                error: body(1)?,
                usage: None,
            };
            claim(args, Actor::from(seat(0)?), event)?.1
        }
        "cancel" => {
            let event = Event::Cancel {
                seat: seat(0)?,
                reason: args.rest.get(1..).unwrap_or_default().join(" "),
            };
            claim(args, leader(args), event)?.1
        }
        "close" => {
            let event = Event::Close {
                outcome: args.rest.join(" "),
            };
            claim(args, leader(args), event)?.1
        }
        "" | "help" => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        other => return Err(format!("unknown command `{other}`; see `swarm help`")),
    })
}
