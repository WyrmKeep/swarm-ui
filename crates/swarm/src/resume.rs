use std::fmt::Write;

use swarm_tape::{Ended, Event, Ms, Reel, SeatView, Stage, Swarm};

use crate::text;

const LAST_POSTS: usize = 10;
const RULES: &str = "## Rules that are easy to forget

- A seat runs once. More work for a seat that has started, even one line, is a new seat in a new plan.
- Only the user confirms profiles and the budget. `swarm confirm` refuses in your shell: run `swarm wait --for cast` and wait.
- A spawn is a claim. Start a worker only if `swarm spawn` exited 0. In omp the `task` tool makes the claim for you.
";

fn count(number: u32, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

fn counts(swarm: &Swarm) -> String {
    let tally = swarm.tally();
    let parts: Vec<String> = [
        (tally.planned, "planned"),
        (tally.cast, "cast"),
        (tally.spawning, "spawning"),
        (tally.active, "working"),
        (tally.done, "done"),
        (tally.failed, "failed"),
        (tally.cancelled, "cancelled"),
    ]
    .into_iter()
    .filter(|(number, _)| *number > 0)
    .map(|(number, word)| format!("{number} {word}"))
    .collect();
    let seats = count(tally.seats, "seat", "seats");
    if parts.is_empty() {
        seats
    } else {
        format!("{seats}: {}", parts.join(", "))
    }
}

fn state(out: &mut String, swarm: &Swarm, now: Ms, limit: Ms) {
    let (opened, heard) = swarm.span().unwrap_or((now, now));
    let _ = writeln!(
        out,
        "State: {} · {} · {} · {} over {}",
        text::phase_word(swarm.phase(now, limit)),
        counts(swarm),
        text::spend(swarm).unwrap_or_else(|| "no budget set".to_owned()),
        count(swarm.posts(), "post", "posts"),
        text::span(heard.saturating_sub(opened))
    );
    let lead = swarm.lead();
    let used: Vec<String> = [
        (lead.micros > 0).then(|| text::money(lead.micros)),
        (lead.tokens() > 0).then(|| format!("{} tokens", text::tokens(lead.tokens()))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !used.is_empty() {
        let _ = writeln!(
            out,
            "\nThe coordinator has used {} so far. Its `--usage` is a running total: start yours from this, not from zero.",
            used.join(" and ")
        );
    }
}

fn threads(out: &mut String, swarm: &Swarm) {
    let _ = writeln!(out, "\n## Threads\n");
    for roll in swarm.rolls() {
        let goal = if roll.thread.goal.is_empty() {
            String::new()
        } else {
            format!(" ({})", roll.thread.goal)
        };
        let cost = if roll.micros > 0 {
            format!(", {}", text::money(roll.micros))
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "- `{}` {}, {}/{} done{cost}: {}{goal}",
            roll.thread.id,
            text::thread_word(roll.state),
            roll.tally.done,
            roll.tally.seats,
            roll.thread.title
        );
    }
    if swarm.threads().is_empty() {
        let _ = writeln!(out, "None yet.");
    }
}

fn result(seat: SeatView<'_>) -> Option<String> {
    let (_, how) = seat.ended()?;
    Some(match how {
        Ended::Done { summary, .. } if summary.trim().is_empty() => "result: no summary".to_owned(),
        Ended::Done { summary, .. } => format!("result: {}", text::gist(summary)),
        Ended::Failed { error, .. } => format!("error: {}", text::gist(error)),
        Ended::Cancelled { reason, .. } if reason.trim().is_empty() => "cancelled".to_owned(),
        Ended::Cancelled { reason, .. } => format!("cancelled: {}", text::gist(reason)),
    })
}

fn details(swarm: &Swarm, seat: SeatView<'_>, now: Ms, limit: Ms) -> Vec<String> {
    let mut lines = vec![format!("task: {}", text::gist(seat.task()))];
    if seat.stage().waits() {
        if swarm.held(seat) {
            lines.push(format!(
                "held: {} did not finish, so this seat cannot start",
                text::held_by(swarm, seat)
            ));
        } else if swarm.waits(seat).next().is_some() {
            lines.push(format!("waits for: {}", text::waits_for(swarm, seat)));
        }
    }
    if !seat.owns().is_empty() {
        let owns: Vec<String> = seat.owns().iter().map(|path| format!("`{path}`")).collect();
        lines.push(format!("owns: {}", owns.join(", ")));
    }
    if !seat.check().is_empty() {
        let passed = seat.checked().is_some_and(|checked| checked.passed());
        lines.push(format!(
            "check: `{}`{}",
            text::gist(seat.check()),
            if passed { " (passed)" } else { "" }
        ));
    }
    if seat.stage() == Stage::Active && !seat.doing().is_empty() {
        lines.push(format!("doing: {}", text::gist(seat.doing())));
    }
    if seat.quiet(now, limit) {
        lines.push(format!(
            "quiet: nothing heard for {}",
            text::span(now.saturating_sub(seat.heard().unwrap_or(now)))
        ));
    }
    if seat.usage().micros > 0 {
        lines.push(format!("cost: {}", text::money(seat.usage().micros)));
    }
    lines.extend(result(seat));
    lines
}

fn seats(out: &mut String, swarm: &Swarm, now: Ms, limit: Ms) {
    let _ = writeln!(out, "\n## Seats\n");
    for seat in swarm.seats() {
        let stage = match (seat.stage(), seat.pick(), seat.profile()) {
            (Stage::Planned, Some(pick), _) => format!("planned, offered `{}`", pick.profile),
            (stage, _, Some(profile)) => {
                let model = seat.run().map_or("", |run| run.model.as_str());
                let model = if model.is_empty() {
                    String::new()
                } else {
                    format!(" ({model})")
                };
                format!("{} on `{profile}`{model}", text::stage_word(stage))
            }
            (stage, _, None) => text::stage_word(stage).to_owned(),
        };
        let _ = writeln!(out, "- `{}` in `{}`: {stage}", seat.name(), seat.thread());
        for line in details(swarm, seat, now, limit) {
            let _ = writeln!(out, "  - {line}");
        }
    }
    if swarm.tally().seats == 0 {
        let _ = writeln!(out, "None yet. The plan comes first.");
    }
}

fn user(out: &mut String, swarm: &Swarm) {
    let _ = writeln!(out, "\n## Waiting for the user\n");
    let unconfirmed: Vec<String> = swarm
        .seats()
        .filter(|seat| seat.stage() == Stage::Planned)
        .map(|seat| match seat.pick() {
            Some(pick) => format!("`{}` (offered `{}`)", seat.name(), pick.profile),
            None => format!("`{}` (not offered yet: run `swarm offer`)", seat.name()),
        })
        .collect();
    if !unconfirmed.is_empty() {
        let _ = writeln!(
            out,
            "- To confirm a profile: {}. Run `swarm wait --for cast`.",
            unconfirmed.join(", ")
        );
    }
    if swarm.broke() {
        let _ = writeln!(
            out,
            "- The budget is spent: {} of {}. Only the user can raise it. Run `swarm wait --for budget`.",
            text::money(swarm.spent()),
            text::money(swarm.budget())
        );
    }
    if unconfirmed.is_empty() && !swarm.broke() {
        let _ = writeln!(out, "Nothing.");
    }
}

fn ready(out: &mut String, swarm: &Swarm) {
    let _ = writeln!(out, "\n## Ready to start now\n");
    let ready: Vec<String> = swarm
        .seats()
        .filter(|seat| swarm.ready(*seat))
        .map(|seat| format!("`{}` on `{}`", seat.name(), seat.profile().unwrap_or("-")))
        .collect();
    if ready.is_empty() {
        let _ = writeln!(out, "No seat.");
    } else if swarm.broke() {
        let _ = writeln!(
            out,
            "{}. The budget is spent, so a spawn is refused until the user raises it.",
            ready.join(", ")
        );
    } else {
        let _ = writeln!(
            out,
            "{}. Start each on exactly its profile.",
            ready.join(", ")
        );
    }
}

fn decisions(out: &mut String, swarm: &Swarm) {
    let _ = writeln!(out, "\n## Decisions\n");
    for decision in swarm.decisions() {
        let _ = writeln!(
            out,
            "- `{}` ({}): {}",
            decision.key,
            decision.by,
            text::gist(&decision.text)
        );
    }
    if swarm.decisions().is_empty() {
        let _ = writeln!(
            out,
            "None yet. Record one with `swarm decide coordinator KEY \"TEXT\"`."
        );
    }
}

fn posts(out: &mut String, reel: &Reel) {
    let _ = writeln!(out, "\n## Last posts\n");
    let all: Vec<String> = reel
        .rows()
        .iter()
        .filter_map(|row| match &row.applied()?.e {
            Event::Post { to, body } => Some(format!(
                "{} → {to}: {}",
                row.applied()?.by,
                text::gist(body)
            )),
            _ => None,
        })
        .collect();
    for post in &all[all.len().saturating_sub(LAST_POSTS)..] {
        let _ = writeln!(out, "- {post}");
    }
    if all.is_empty() {
        let _ = writeln!(out, "None.");
    }
}

pub fn page(reel: &Reel, now: Ms, limit: Ms) -> String {
    let swarm = reel.live();
    let mut out = String::new();
    if let Some(goal) = swarm.goal() {
        let _ = writeln!(out, "# {}\n", goal.title);
        if !goal.line.is_empty() {
            let _ = writeln!(out, "{}\n", goal.line);
        }
    }
    state(&mut out, swarm, now, limit);
    threads(&mut out, swarm);
    seats(&mut out, swarm, now, limit);
    user(&mut out, swarm);
    ready(&mut out, swarm);
    decisions(&mut out, swarm);
    posts(&mut out, reel);
    let _ = write!(out, "\n{RULES}");
    out
}
