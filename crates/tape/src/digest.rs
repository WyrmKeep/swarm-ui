use std::fmt::Write;

use crate::fold::{Ended, Life, Swarm};

fn how(out: &mut String, ended: &Ended) {
    let (word, run) = match ended {
        Ended::Done { run, .. } => ("done", Some(run)),
        Ended::Failed { run, .. } => ("failed", Some(run)),
        Ended::Cancelled { run, .. } => ("cancelled", run.as_ref()),
    };
    let _ = write!(out, "{word}({})", run.map_or("-", |run| &run.profile));
}

fn join<'a>(out: &mut String, items: impl Iterator<Item = &'a str>) {
    for (at, item) in items.enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(item);
    }
}

impl Swarm {
    pub fn digest(&self) -> String {
        let mut out = String::new();
        match self {
            Self::Empty => out.push_str("empty"),
            Self::Open(open) => {
                let _ = write!(out, "open posts={} threads=", open.posts);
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
                    out.push_str("}:");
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
                let _ = write!(out, "closed posts={} threads=", closed.posts);
                join(
                    &mut out,
                    closed.threads.iter().map(|thread| thread.id.as_str()),
                );
                out.push_str(" [");
                for (at, seat) in closed.seats.iter().enumerate() {
                    if at > 0 {
                        out.push(';');
                    }
                    let _ = write!(out, "{}@{}#{}:", seat.name, seat.thread, seat.said);
                    how(&mut out, &seat.how);
                }
                out.push(']');
            }
        }
        out
    }
}
