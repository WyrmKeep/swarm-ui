use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::process::ExitCode;

use swarm_tape::{Actor, Ended, Event, Line, Ms, Phase, Reel, Row, SeatView, Swarm, Usage};

use crate::cmd::Args;
use crate::{store, text};

const GIST_CHARS: usize = 120;
const ELLIPSIS: &str = "…";
const NOTHING: &str = "-";
const MIN_FENCE: usize = 3;
const MILLIS: Ms = 1000;
const TENTHS: Ms = 10;
const NO_TAPE: &str = "no tape here: `swarm plan --new < plan.json` opens one";
const NO_SWARM: &str = "the tape holds no swarm yet";
const NONE_REPORTED: &str = "none reported";

pub struct Note<'a> {
    pub at: Ms,
    pub tool: Option<&'a str>,
    pub text: &'a str,
}

pub fn load(args: &Args) -> Result<Reel, String> {
    let tape = store::resolve(args.flag("tape")).ok_or_else(|| NO_TAPE.to_owned())?;
    let reel = store::load(&tape).map_err(|error| format!("{}: {error}", tape.display()))?;
    if matches!(reel.live(), Swarm::Empty) {
        return Err(NO_SWARM.to_owned());
    }
    Ok(reel)
}

pub fn stamped(reel: &Reel) -> impl Iterator<Item = (Ms, &Line)> {
    reel.rows()
        .iter()
        .filter_map(Row::applied)
        .scan(Ms::MIN, |heard, line| {
            *heard = line.t.max(*heard);
            Some((*heard, line))
        })
}

pub fn notes(reel: &Reel) -> BTreeMap<&str, Vec<Note<'_>>> {
    let mut by_seat: BTreeMap<&str, Vec<Note<'_>>> = BTreeMap::new();
    for (at, line) in stamped(reel) {
        if let (Actor::Seat(seat), Event::Note { text, tool, .. }) = (&line.by, &line.e) {
            by_seat.entry(seat).or_default().push(Note {
                at,
                tool: tool.as_deref().filter(|tool| !tool.is_empty()),
                text,
            });
        }
    }
    by_seat
}

pub fn prompt_tokens(usage: &Usage) -> u64 {
    usage
        .input
        .saturating_add(usage.cache_read)
        .saturating_add(usage.cache_write)
}

fn count(number: usize, word: &str) -> String {
    format!("{number} {word}{}", if number == 1 { "" } else { "s" })
}

fn gist(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    match line.char_indices().nth(GIST_CHARS) {
        Some((end, _)) => format!("{}{ELLIPSIS}", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

fn cell(text: &str) -> String {
    let line = gist(text);
    if line.is_empty() {
        NOTHING.to_owned()
    } else {
        line.replace('|', "\\|")
    }
}

fn indented(text: &str) -> String {
    text.trim().lines().collect::<Vec<_>>().join("\n  ")
}

fn seconds(ms: Ms) -> String {
    format!("{}.{}s", ms / MILLIS, ms % MILLIS / (MILLIS / TENTHS))
}

fn table(head: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = format!("| {} |\n|{}\n", head.join(" | "), "---|".repeat(head.len()));
    for row in rows {
        let _ = writeln!(out, "| {} |", row.join(" | "));
    }
    out
}

fn fence(text: &str) -> String {
    let longest = text
        .split(|mark| mark != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat((longest + 1).max(MIN_FENCE))
}

fn token_cell(usage: &Usage) -> String {
    if usage.tokens() == 0 {
        return NOTHING.to_owned();
    }
    let mut cell = format!(
        "{} in, {} out",
        text::tokens(prompt_tokens(usage)),
        text::tokens(usage.output)
    );
    if usage.cache_read > 0 {
        let _ = write!(cell, " ({} cached)", text::tokens(usage.cache_read));
    }
    cell
}

fn cost_cell(micros: u64) -> String {
    if micros == 0 {
        NOTHING.to_owned()
    } else {
        text::money(micros)
    }
}

fn everything(swarm: &Swarm) -> Usage {
    swarm
        .seats()
        .map(SeatView::usage)
        .chain([swarm.lead()])
        .fold(Usage::default(), |sum, usage| Usage {
            input: sum.input.saturating_add(usage.input),
            output: sum.output.saturating_add(usage.output),
            cache_read: sum.cache_read.saturating_add(usage.cache_read),
            cache_write: sum.cache_write.saturating_add(usage.cache_write),
            micros: sum.micros.saturating_add(usage.micros),
        })
}

fn check_cell(seat: SeatView<'_>) -> String {
    match seat.checked() {
        Some(done) if done.passed() => format!("passed in {}", seconds(done.ms)),
        Some(done) => format!("failed (exit {})", done.exit),
        None if seat.check().is_empty() => NOTHING.to_owned(),
        None => "not passed".to_owned(),
    }
}

fn profile_cell(seat: SeatView<'_>) -> String {
    let Some(profile) = seat.profile() else {
        return NOTHING.to_owned();
    };
    match seat.run() {
        Some(run) if !run.model.is_empty() => cell(&format!("{profile} ({})", run.model)),
        _ => cell(profile),
    }
}

fn result_cell(seat: SeatView<'_>) -> String {
    match seat.ended() {
        Some((
            _,
            Ended::Done { summary: text, .. }
            | Ended::Failed { error: text, .. }
            | Ended::Cancelled { reason: text, .. },
        )) => cell(text),
        None => NOTHING.to_owned(),
    }
}

pub fn tool_calls(notes: &[Note<'_>]) -> usize {
    notes.iter().filter(|note| note.tool.is_some()).count()
}

fn tools_cell(by_seat: &BTreeMap<&str, Vec<Note<'_>>>, seat: SeatView<'_>) -> String {
    if seat.run().is_none() {
        return NOTHING.to_owned();
    }
    by_seat
        .get(seat.name())
        .map_or(0, |notes| tool_calls(notes))
        .to_string()
}

fn opening(swarm: &Swarm, phase: Phase) -> String {
    let goal = swarm.goal().cloned().unwrap_or_default();
    let mut out = format!("# {}\n\n", goal.title);
    if !goal.line.is_empty() {
        let _ = writeln!(out, "{}\n", goal.line);
    }
    let outcome = match swarm.outcome() {
        None => "still open".to_owned(),
        Some("") => "closed".to_owned(),
        Some(text) => format!("closed: {}", indented(text)),
    };
    let _ = writeln!(out, "- **Outcome:** {outcome}");
    let _ = writeln!(
        out,
        "- **Phase:** {}: {}",
        text::phase_word(phase),
        text::headline(swarm, phase)
    );
    out
}

fn totals(swarm: &Swarm) -> String {
    let tally = swarm.tally();
    let (opened, last) = swarm.span().unwrap_or_default();
    let mut duration = text::span(last.saturating_sub(opened));
    if swarm.outcome().is_none() {
        duration.push_str(" so far");
    }
    let spent = swarm.spent();
    let lead = swarm.lead().micros;
    let spent = match (spent, lead) {
        (0, _) => NONE_REPORTED.to_owned(),
        (_, 0) => text::money(spent),
        _ => format!("{} (coordinator {})", text::money(spent), text::money(lead)),
    };
    let budget = match (swarm.budget(), swarm.broke()) {
        (0, _) => "none".to_owned(),
        (budget, true) => format!("{} (reached)", text::money(budget)),
        (budget, false) => text::money(budget),
    };
    let mut rows = vec![
        vec![
            "Seats done".to_owned(),
            format!("{} of {}", tally.done, tally.seats),
        ],
        vec!["Seats failed".to_owned(), tally.failed.to_string()],
        vec!["Seats cancelled".to_owned(), tally.cancelled.to_string()],
    ];
    if tally.ended() < tally.seats {
        rows.push(vec![
            "Seats not ended".to_owned(),
            (tally.seats - tally.ended()).to_string(),
        ]);
    }
    let used = everything(swarm);
    let tokens = if used.tokens() == 0 {
        NONE_REPORTED.to_owned()
    } else {
        token_cell(&used)
    };
    rows.extend([
        vec!["Duration".to_owned(), duration],
        vec!["Posts".to_owned(), swarm.posts().to_string()],
        vec!["Spent".to_owned(), spent],
        vec!["Budget".to_owned(), budget],
        vec!["Tokens".to_owned(), tokens],
    ]);
    format!("## Totals\n\n{}", table(&["Measure", "Value"], &rows))
}

fn threads(swarm: &Swarm) -> String {
    let rows: Vec<Vec<String>> = swarm
        .rolls()
        .iter()
        .map(|roll| {
            vec![
                cell(&roll.thread.id),
                cell(&roll.thread.title),
                text::thread_word(roll.state).to_owned(),
                format!("{} of {}", roll.tally.done, roll.tally.seats),
                cost_cell(roll.micros),
            ]
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "## Threads\n\n{}",
        table(&["Thread", "Title", "State", "Seats done", "Cost"], &rows)
    )
}

fn seats(reel: &Reel) -> String {
    let swarm = reel.live();
    let (_, last) = swarm.span().unwrap_or_default();
    let by_seat = notes(reel);
    let rows: Vec<Vec<String>> = swarm
        .seats()
        .map(|seat| {
            let ran = seat.run().map_or_else(
                || NOTHING.to_owned(),
                |run| {
                    let end = seat.ended().map_or(last, |(at, _)| at);
                    text::span(end.saturating_sub(run.at))
                },
            );
            let tools = tools_cell(&by_seat, seat);
            vec![
                seat.name().to_owned(),
                cell(seat.thread()),
                text::stage_word(seat.stage()).to_owned(),
                profile_cell(seat),
                ran,
                tools,
                check_cell(seat),
                token_cell(&seat.usage()),
                cost_cell(seat.usage().micros),
                result_cell(seat),
            ]
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let head = [
        "Seat", "Thread", "Stage", "Profile", "Ran", "Tools", "Check", "Tokens", "Cost", "Result",
    ];
    format!("## Seats\n\n{}", table(&head, &rows))
}

fn failures(swarm: &Swarm) -> String {
    let mut sections = Vec::new();
    for seat in swarm.seats() {
        let Some((at, Ended::Failed { run, error })) = seat.ended() else {
            continue;
        };
        let mut out = format!("## Failed seat: {}\n\n", seat.name());
        let _ = write!(out, "Thread `{}`, profile `{}`", seat.thread(), run.profile);
        if !run.model.is_empty() {
            let _ = write!(out, " ({})", run.model);
        }
        let _ = writeln!(
            out,
            ". Failed at {}, {} after it started.\n",
            text::clock(at),
            text::span(at.saturating_sub(run.at))
        );
        let error = error.trim();
        if error.is_empty() {
            out.push_str("It gave no error text.\n");
        } else {
            let fence = fence(error);
            let _ = writeln!(out, "{fence}text\n{error}\n{fence}");
        }
        sections.push(out);
    }
    sections.join("\n")
}

fn decisions(swarm: &Swarm) -> String {
    if swarm.decisions().is_empty() {
        return String::new();
    }
    let mut out = String::from("## Decisions\n\n");
    for decision in swarm.decisions() {
        let _ = writeln!(
            out,
            "- **{}** ({}, {}): {}",
            decision.key,
            decision.by,
            text::clock(decision.at),
            indented(&decision.text)
        );
    }
    out
}

fn said(head: String, text: &str) -> String {
    match gist(text).as_str() {
        "" => head,
        line => format!("{head}: {line}"),
    }
}

fn change(line: &Line) -> Option<String> {
    Some(match &line.e {
        Event::Plan(plan) => format!(
            "plan: {}, {}",
            count(plan.seats.len(), "seat"),
            count(plan.threads.len(), "thread")
        ),
        Event::Offer(offer) => format!(
            "offer: {}, {}",
            count(offer.profiles.len(), "profile"),
            count(offer.picks.len(), "pick")
        ),
        Event::Confirm { cast, budget } => {
            let mut parts = Vec::new();
            if !cast.is_empty() {
                let profiles: BTreeSet<&str> = cast.values().map(String::as_str).collect();
                parts.push(format!(
                    "cast {} on {}",
                    count(cast.len(), "seat"),
                    profiles.into_iter().collect::<Vec<_>>().join(", ")
                ));
            }
            match budget {
                Some(0) => parts.push("budget lifted".to_owned()),
                Some(micros) => parts.push(format!("budget {}", text::money(*micros))),
                None => {}
            }
            format!("confirm: {}", parts.join("; "))
        }
        Event::Spawn {
            seat,
            profile,
            model,
        } if model.is_empty() => format!("spawn {seat} on {profile}"),
        Event::Spawn {
            seat,
            profile,
            model,
        } => format!("spawn {seat} on {profile} ({model})"),
        Event::Done { summary, .. } => said("done".to_owned(), summary),
        Event::Fail { error, .. } => said("fail".to_owned(), error),
        Event::Cancel { seat, reason } => said(format!("cancel {seat}"), reason),
        Event::Decide { key, text } => said(format!("decide {key}"), text),
        Event::Close { outcome } => said("close".to_owned(), outcome),
        Event::Note { .. } | Event::Post { .. } => return None,
    })
}

fn timeline(reel: &Reel) -> String {
    let (opened, _) = reel.live().span().unwrap_or_default();
    let mut out = String::new();
    for (at, line) in stamped(reel) {
        let Some(change) = change(line) else {
            continue;
        };
        let _ = writeln!(
            out,
            "- {} · +{} · {} · {change}",
            text::clock(at),
            text::span(at.saturating_sub(opened)),
            line.by
        );
    }
    if out.is_empty() {
        return out;
    }
    format!("## Timeline\n\n{out}")
}

pub fn page(reel: &Reel, now: Ms, stall: Ms) -> String {
    let swarm = reel.live();
    let phase = swarm.phase(now, stall);
    [
        opening(swarm, phase),
        totals(swarm),
        threads(swarm),
        seats(reel),
        failures(swarm),
        decisions(swarm),
        timeline(reel),
    ]
    .into_iter()
    .filter(|section| !section.is_empty())
    .collect::<Vec<_>>()
    .join("\n")
}

pub fn run(args: &Args) -> Result<ExitCode, String> {
    let reel = load(args)?;
    print!("{}", page(&reel, store::now(), args.stall()));
    Ok(ExitCode::SUCCESS)
}
