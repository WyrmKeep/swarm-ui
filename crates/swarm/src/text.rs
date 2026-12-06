use std::fmt::Write;

use swarm_tape::{Decision, Ms, Phase, SeatView, Stage, Swarm, ThreadState, Why};

pub const STALL_AFTER: Ms = 300_000;

const MILLIS: Ms = 1000;
const MINUTE: Ms = 60;
const HOUR: Ms = 60 * MINUTE;
const CENT: u64 = 10_000;
const DOLLAR: u64 = 100 * CENT;
const THOUSAND: u64 = 1000;
const MILLION: u64 = THOUSAND * THOUSAND;
const TENTHS: u64 = 10;
const MICRO_DIGITS: usize = 6;
const HUNDRED_MS: Ms = 100;
const GIST_CHARS: usize = 160;
const ELLIPSIS: char = '…';
const SEPARATOR: &str = " · ";

pub fn span(ms: Ms) -> String {
    let secs = ms / MILLIS;
    if secs < MINUTE {
        format!("{secs}s")
    } else if secs < HOUR {
        format!("{}m {:02}s", secs / MINUTE, secs % MINUTE)
    } else {
        format!("{}h {:02}m", secs / HOUR, secs % HOUR / MINUTE)
    }
}

pub fn seconds(ms: Ms) -> String {
    format!("{}.{}s", ms / MILLIS, ms % MILLIS / HUNDRED_MS)
}

pub fn gist(text: &str) -> String {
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

pub fn money(micros: u64) -> String {
    let cents = micros.saturating_add(CENT / 2) / CENT;
    if micros > 0 && cents == 0 {
        return "<$0.01".to_owned();
    }
    format!("${}.{:02}", cents * CENT / DOLLAR, cents % (DOLLAR / CENT))
}

pub fn dollars(text: &str) -> Option<u64> {
    let text = text.trim().trim_start_matches('$');
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(part) || part.len() > MICRO_DIGITS {
        return None;
    }
    let fraction = format!("{part:0<MICRO_DIGITS$}").parse::<u64>().ok()?;
    whole
        .parse::<u64>()
        .ok()?
        .checked_mul(DOLLAR)?
        .checked_add(fraction)
}

pub fn tokens(count: u64) -> String {
    if count < THOUSAND {
        count.to_string()
    } else if count < MILLION {
        format!(
            "{}.{}k",
            count / THOUSAND,
            count % THOUSAND / (THOUSAND / TENTHS)
        )
    } else {
        format!(
            "{}.{}M",
            count / MILLION,
            count % MILLION / (MILLION / TENTHS)
        )
    }
}

pub fn clock(ms: Ms) -> String {
    let secs = libc::time_t::try_from(ms / MILLIS).unwrap_or(0);
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&raw const secs, &raw mut parts) };
    format!("{:02}:{:02}", parts.tm_hour, parts.tm_min)
}

pub fn phase_word(phase: Phase) -> &'static str {
    match phase {
        Phase::Empty => "empty",
        Phase::Planning => "planning",
        Phase::Preflight => "pre-flight",
        Phase::Spawning => "spawning",
        Phase::Active => "active",
        Phase::Stalled => "stalled",
        Phase::Error => "error",
        Phase::Complete => "complete",
    }
}

pub fn stage_word(stage: Stage) -> &'static str {
    match stage {
        Stage::Planned => "planned",
        Stage::Cast => "cast",
        Stage::Spawning => "spawning",
        Stage::Active => "working",
        Stage::Done => "done",
        Stage::Failed => "failed",
        Stage::Cancelled => "cancelled",
    }
}

pub fn thread_word(state: ThreadState) -> &'static str {
    match state {
        ThreadState::Waiting => "waiting",
        ThreadState::Moving => "moving",
        ThreadState::Done => "done",
        ThreadState::Failed => "failed",
    }
}

fn blockers<'a>(swarm: &'a Swarm, seat: SeatView<'a>) -> impl Iterator<Item = SeatView<'a>> + 'a {
    swarm.waits(seat).filter_map(|name| swarm.seat(name))
}

fn named_stages<'a>(seats: impl Iterator<Item = SeatView<'a>>) -> String {
    seats
        .map(|seat| format!("{} ({})", seat.name(), stage_word(seat.stage())))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn waits_for(swarm: &Swarm, seat: SeatView<'_>) -> String {
    named_stages(blockers(swarm, seat))
}

pub fn held_by(swarm: &Swarm, seat: SeatView<'_>) -> String {
    named_stages(blockers(swarm, seat).filter(|dep| dep.stage().ended()))
}

pub fn spend(swarm: &Swarm) -> Option<String> {
    let (spent, budget) = (swarm.spent(), swarm.budget());
    match (spent, budget) {
        (0, 0) => None,
        (_, 0) => Some(format!("spent {}", money(spent))),
        _ => Some(format!("spent {} of {}", money(spent), money(budget))),
    }
}

pub fn refusal(swarm: &Swarm, seat: &str, why: Why) -> Option<String> {
    let view = swarm.seat(seat)?;
    match why {
        Why::Waits => {
            let held = held_by(swarm, view);
            let waits = waits_for(swarm, view);
            Some(if held.is_empty() {
                format!(
                    "{seat} still waits for: {waits}\nRun `swarm wait --for ready {seat}`; it returns when {seat} can start.\n"
                )
            } else {
                format!(
                    "{seat} waits for: {waits}\n{held} ended without finishing, so {seat} cannot start: send a plan without it in `after`, or cancel {seat}.\n"
                )
            })
        }
        Why::Spent => Some(format!(
            "spent {} of the {} budget. Only the user can raise it: run `swarm wait --for budget`.\n",
            money(swarm.spent()),
            money(swarm.budget())
        )),
        _ => None,
    }
}

pub fn decisions(decisions: &[Decision]) -> String {
    let width = |part: fn(&Decision) -> &str| {
        decisions
            .iter()
            .map(|decision| part(decision).len())
            .max()
            .unwrap_or(0)
    };
    let (keys, authors) = (
        width(|decision| &decision.key),
        width(|decision| decision.by.as_str()),
    );
    decisions
        .iter()
        .map(|decision| {
            format!(
                "{:<keys$}  {:<authors$}  {}\n",
                decision.key,
                decision.by.as_str(),
                decision
                    .text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect()
}

pub fn headline(swarm: &Swarm, phase: Phase) -> String {
    let tally = swarm.tally();
    let seats = |count: u32| if count == 1 { "seat" } else { "seats" };
    match phase {
        Phase::Empty => "No swarm on this tape yet".to_owned(),
        Phase::Planning => "The coordinator is planning the work".to_owned(),
        Phase::Preflight => format!(
            "{} {} for you to confirm a model",
            tally.planned,
            if tally.planned == 1 {
                "seat waits"
            } else {
                "seats wait"
            }
        ),
        Phase::Spawning => format!(
            "Starting {} {}",
            tally.cast + tally.spawning,
            seats(tally.cast + tally.spawning)
        ),
        Phase::Active if tally.live() == 0 => {
            format!(
                "All {} {} ended; the coordinator is wrapping up",
                tally.seats,
                seats(tally.seats)
            )
        }
        Phase::Active => format!(
            "{} of {} {} done, {} working",
            tally.done,
            tally.seats,
            seats(tally.seats),
            tally.live()
        ),
        Phase::Stalled if tally.cast > 0 && tally.live() == 0 && swarm.broke() => format!(
            "Budget reached: {} of {}; {} {} to start",
            money(swarm.spent()),
            money(swarm.budget()),
            tally.cast,
            if tally.cast == 1 {
                "seat waits"
            } else {
                "seats wait"
            }
        ),
        Phase::Stalled => "Nobody has written to the tape for a while".to_owned(),
        Phase::Error if tally.cast > 0 => {
            let held = u32::try_from(swarm.seats().filter(|seat| swarm.held(*seat)).count())
                .unwrap_or(u32::MAX);
            format!(
                "{held} {} for a seat that did not finish",
                if held == 1 {
                    "seat waits"
                } else {
                    "seats wait"
                }
            )
        }
        Phase::Error => format!(
            "{} {} failed and nothing is running",
            tally.failed,
            seats(tally.failed)
        ),
        Phase::Complete if tally.seats == 0 => "Closed before any seat was planned".to_owned(),
        Phase::Complete => format!(
            "Closed with {} of {} {} done",
            tally.done,
            tally.seats,
            seats(tally.seats)
        ),
    }
}

pub fn status(swarm: &Swarm, now: Ms, limit: Ms) -> String {
    let phase = swarm.phase(now, limit);
    let mut out = String::new();
    let Some(goal) = swarm.goal() else {
        return format!("{}\n", headline(swarm, phase));
    };
    let _ = writeln!(out, "{}", goal.title);
    if !goal.line.is_empty() {
        let _ = writeln!(out, "{}", goal.line);
    }
    let (opened, heard) = swarm.span().unwrap_or((now, now));
    let posts = swarm.posts();
    let _ = writeln!(
        out,
        "{} · {} · {} {} over {}{}",
        phase_word(phase),
        headline(swarm, phase),
        posts,
        if posts == 1 { "post" } else { "posts" },
        span(heard.saturating_sub(opened)),
        spend(swarm).map_or_else(String::new, |spend| format!("{SEPARATOR}{spend}"))
    );
    let _ = writeln!(out, "\nthreads");
    for roll in swarm.rolls() {
        let _ = writeln!(
            out,
            "  {:<12} {:<8} {}/{}  {}",
            roll.thread.id,
            thread_word(roll.state),
            roll.tally.done,
            roll.tally.seats,
            roll.thread.title
        );
    }
    let _ = writeln!(out, "\nseats");
    for seat in swarm.seats() {
        let model = seat.run().map_or("", |run| run.model.as_str());
        let _ = writeln!(
            out,
            "  {:<16} {:<10} {:<9} {:<18} {:<22} {}",
            seat.name(),
            seat.thread(),
            stage_word(seat.stage()),
            seat.profile().unwrap_or("-"),
            model,
            about(swarm, seat, now, limit)
        );
    }
    out
}

fn about(swarm: &Swarm, seat: SeatView<'_>, now: Ms, limit: Ms) -> String {
    let mut parts = vec![match seat.stage() {
        Stage::Planned => seat
            .pick()
            .map_or_else(String::new, |pick| format!("offered {}", pick.profile)),
        Stage::Active if seat.quiet(now, limit) => format!("quiet · {}", seat.doing()),
        _ => seat.doing().to_owned(),
    }];
    if seat.stage().waits() {
        parts.push(if swarm.held(seat) {
            format!("held: {} did not finish", held_by(swarm, seat))
        } else {
            let waits = waits_for(swarm, seat);
            if waits.is_empty() {
                waits
            } else {
                format!("waits for {waits}")
            }
        });
    }
    if seat.checked().is_some_and(|checked| checked.passed()) {
        parts.push("check passed".to_owned());
    }
    if seat.usage().micros > 0 {
        parts.push(money(seat.usage().micros));
    }
    parts.retain(|part| !part.is_empty());
    parts.join(SEPARATOR)
}
