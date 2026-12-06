use std::fmt::Write;

use swarm_tape::event::overlap;
use swarm_tape::{Decision, Ended, SeatView, Swarm};

fn indent(text: &str) -> String {
    text.trim().replace('\n', "\n  ")
}

fn paths(seat: SeatView<'_>, swarm: &Swarm) -> Option<String> {
    let mine = seat.owns();
    let others: Vec<(&str, &str)> = swarm
        .seats()
        .filter(|other| other.name() != seat.name() && !other.stage().ended())
        .flat_map(|other| {
            other
                .owns()
                .iter()
                .map(move |path| (path.as_str(), other.name()))
        })
        .filter(|(path, _)| !mine.iter().any(|own| overlap(own, path)))
        .collect();
    if mine.is_empty() && others.is_empty() {
        return None;
    }
    let mut out = String::from("## Files\n");
    if !mine.is_empty() {
        out.push_str("\nYou own these paths. Edit nothing else:\n\n");
        for path in mine {
            let _ = writeln!(out, "- `{path}`");
        }
    }
    if !others.is_empty() {
        out.push_str("\nThese paths belong to other seats. Do not edit them:\n\n");
        for (path, owner) in others {
            let _ = writeln!(out, "- `{path}` ({owner})");
        }
    }
    Some(out)
}

fn check(seat: SeatView<'_>) -> Option<String> {
    let (name, command) = (seat.name(), seat.check());
    (!command.is_empty()).then(|| {
        format!(
            "## Check\n\nYour result is accepted only when this command exits 0 in the project folder:\n\n```sh\n{command}\n```\n\nRun `swarm check {name}` before you finish, and fix what it shows until it passes. If it cannot pass, say why in your final answer.\n"
        )
    })
}

fn results(seat: SeatView<'_>, swarm: &Swarm) -> Option<String> {
    let mut out = String::new();
    for name in seat.after() {
        let Some((_, Ended::Done { summary, .. })) =
            swarm.seat(name).and_then(|before| before.ended())
        else {
            continue;
        };
        let _ = match summary.trim() {
            "" => writeln!(out, "- `{name}` finished with no summary"),
            summary => writeln!(out, "- `{name}`: {}", indent(summary)),
        };
    }
    (!out.is_empty()).then(|| format!("## What the seats before you reported\n\n{out}"))
}

fn decisions(seat: SeatView<'_>, all: &[Decision]) -> String {
    let mut out = String::from("## Decisions\n\n");
    for decision in all {
        let _ = writeln!(
            out,
            "- `{}` ({}): {}",
            decision.key,
            decision.by,
            indent(&decision.text)
        );
    }
    if !all.is_empty() {
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "Record a decision other seats need with `swarm decide {} KEY \"TEXT\"`. Read them all with `swarm decisions`.",
        seat.name()
    );
    out
}

pub fn page(swarm: &Swarm, name: &str) -> Option<String> {
    let seat = swarm.seat(name)?;
    let sections = [
        paths(seat, swarm),
        check(seat),
        results(seat, swarm),
        Some(decisions(seat, swarm.decisions())),
    ];
    Some(
        sections
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
