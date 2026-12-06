use std::fmt::Write;

use crate::event::Usage;
use crate::fold::{Decision, Ended, Life, Swarm};

fn how(out: &mut String, ended: &Ended) {
    let (word, run) = match ended {
        Ended::Done { run, .. } => ("done", Some(run)),
        Ended::Failed { run, .. } => ("failed", Some(run)),
        Ended::Cancelled { run, .. } => ("cancelled", run.as_ref()),
    };
    let _ = write!(out, "{word}({})", run.map_or("-", |run| &run.profile));
    if matches!(ended, Ended::Done { check: Some(check), .. } if check.passed()) {
        out.push('+');
    }
}

fn join<'a>(out: &mut String, items: impl Iterator<Item = &'a str>) {
    for (at, item) in items.enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(item);
    }
}

fn ledger(out: &mut String, posts: u32, budget: u64, lead: Usage, decisions: &[Decision]) {
    let _ = write!(
        out,
        " posts={posts} budget={budget} lead={} decided=",
        lead.micros
    );
    join(out, decisions.iter().map(|decision| decision.key.as_str()));
    out.push_str(" threads=");
}

impl Swarm {
    pub fn digest(&self) -> String {
        let mut out = String::new();
        match self {
            Self::Empty => out.push_str("empty"),
            Self::Open(open) => {
                out.push_str("open");
                ledger(
                    &mut out,
                    open.posts,
                    open.budget,
                    open.lead,
                    &open.decisions,
                );
                join(
                    &mut out,
                    open.threads.iter().map(|thread| thread.id.as_str()),
                );
                out.push_str(" profiles=");
                join(
                    &mut out,
                    open.profiles.iter().map(|known| known.name.as_str()),
                );
                out.push_str(" [");
                for (at, seat) in open.seats.iter().enumerate() {
                    if at > 0 {
                        out.push(';');
                    }
                    let pick = seat.pick.as_ref().map_or("-", |pick| &pick.profile);
                    let _ = write!(out, "{}@{}#{}?{pick}{{", seat.name, seat.thread, seat.said);
                    join(&mut out, seat.needs.iter().map(String::as_str));
                    out.push_str("}<");
                    join(&mut out, seat.after.iter().map(String::as_str));
                    out.push_str(">|");
                    join(&mut out, seat.owns.iter().map(String::as_str));
                    out.push('|');
                    if !seat.check.is_empty() {
                        out.push('!');
                    }
                    let _ = write!(out, "${}:", seat.usage.micros);
                    match &seat.life {
                        Life::Planned => out.push_str("planned"),
                        Life::Cast { profile } => {
                            let _ = write!(out, "cast({profile})");
                        }
                        Life::Spawning { run } => {
                            let _ = write!(out, "spawning({})", run.profile);
                        }
                        Life::Active { run, .. } => {
                            let _ = write!(out, "active({})", run.profile);
                        }
                        Life::Ended { how: ended, .. } => how(&mut out, ended),
                    }
                }
                out.push(']');
            }
            Self::Closed(closed) => {
                out.push_str("closed");
                ledger(
                    &mut out,
                    closed.posts,
                    closed.budget,
                    closed.lead,
                    &closed.decisions,
                );
                join(
                    &mut out,
                    closed.threads.iter().map(|thread| thread.id.as_str()),
                );
                out.push_str(" [");
                for (at, seat) in closed.seats.iter().enumerate() {
                    if at > 0 {
                        out.push(';');
                    }
                    let _ = write!(
                        out,
                        "{}@{}#{}${}:",
                        seat.name, seat.thread, seat.said, seat.usage.micros
                    );
                    how(&mut out, &seat.how);
                }
                out.push(']');
            }
        }
        out
    }
}
