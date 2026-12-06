use crate::event::{Goal, Ms, Pick, Profile, Thread};
use crate::fold::{Ended, Life, Run, Seat, Settled, Swarm};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Empty,
    Planning,
    Preflight,
    Spawning,
    Active,
    Stalled,
    Error,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Planned,
    Cast,
    Spawning,
    Active,
    Done,
    Failed,
    Cancelled,
}

impl Stage {
    pub fn live(self) -> bool {
        matches!(self, Self::Spawning | Self::Active)
    }

    pub fn ended(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }

    pub fn waits(self) -> bool {
        matches!(self, Self::Planned | Self::Cast)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub seats: u32,
    pub planned: u32,
    pub cast: u32,
    pub spawning: u32,
    pub active: u32,
    pub done: u32,
    pub failed: u32,
    pub cancelled: u32,
}

impl Tally {
    pub fn live(&self) -> u32 {
        self.spawning + self.active
    }

    pub fn ended(&self) -> u32 {
        self.done + self.failed + self.cancelled
    }

    pub fn waiting(&self) -> u32 {
        self.planned + self.cast
    }

    fn count(&mut self, stage: Stage) {
        self.seats += 1;
        *match stage {
            Stage::Planned => &mut self.planned,
            Stage::Cast => &mut self.cast,
            Stage::Spawning => &mut self.spawning,
            Stage::Active => &mut self.active,
            Stage::Done => &mut self.done,
            Stage::Failed => &mut self.failed,
            Stage::Cancelled => &mut self.cancelled,
        } += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadState {
    Waiting,
    Moving,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadRoll<'a> {
    pub thread: &'a Thread,
    pub tally: Tally,
    pub state: ThreadState,
}

#[derive(Clone, Copy, Debug)]
pub enum SeatView<'a> {
    Open(&'a Seat),
    Settled(&'a Settled),
}

fn ended_stage(how: &Ended) -> Stage {
    match how {
        Ended::Done { .. } => Stage::Done,
        Ended::Failed { .. } => Stage::Failed,
        Ended::Cancelled { .. } => Stage::Cancelled,
    }
}

impl<'a> SeatView<'a> {
    pub fn name(self) -> &'a str {
        match self {
            Self::Open(seat) => &seat.name,
            Self::Settled(seat) => &seat.name,
        }
    }

    pub fn thread(self) -> &'a str {
        match self {
            Self::Open(seat) => &seat.thread,
            Self::Settled(seat) => &seat.thread,
        }
    }

    pub fn task(self) -> &'a str {
        match self {
            Self::Open(seat) => &seat.task,
            Self::Settled(seat) => &seat.task,
        }
    }

    pub fn said(self) -> u32 {
        match self {
            Self::Open(seat) => seat.said,
            Self::Settled(seat) => seat.said,
        }
    }

    pub fn needs(self) -> &'a [String] {
        match self {
            Self::Open(seat) => &seat.needs,
            Self::Settled(_) => &[],
        }
    }

    pub fn pick(self) -> Option<&'a Pick> {
        match self {
            Self::Open(seat) => seat.pick.as_ref(),
            Self::Settled(_) => None,
        }
    }

    pub fn stage(self) -> Stage {
        match self {
            Self::Open(seat) => match &seat.life {
                Life::Planned => Stage::Planned,
                Life::Cast { .. } => Stage::Cast,
                Life::Spawning { .. } => Stage::Spawning,
                Life::Active { .. } => Stage::Active,
                Life::Ended { how, .. } => ended_stage(how),
            },
            Self::Settled(seat) => ended_stage(&seat.how),
        }
    }

    pub fn run(self) -> Option<&'a Run> {
        match self {
            Self::Open(seat) => seat.life.run(),
            Self::Settled(seat) => seat.how.run(),
        }
    }

    pub fn profile(self) -> Option<&'a str> {
        match self {
            Self::Open(Seat {
                life: Life::Cast { profile },
                ..
            }) => Some(profile),
            _ => self.run().map(|run| run.profile.as_str()),
        }
    }

    pub fn doing(self) -> &'a str {
        match self {
            Self::Open(Seat {
                life: Life::Active { doing, .. },
                ..
            }) => doing,
            _ => "",
        }
    }

    pub fn heard(self) -> Option<Ms> {
        match self {
            Self::Open(seat) => match &seat.life {
                Life::Planned | Life::Cast { .. } => None,
                Life::Spawning { run } => Some(run.at),
                Life::Active { seen, .. } => Some(*seen),
                Life::Ended { at, .. } => Some(*at),
            },
            Self::Settled(seat) => Some(seat.at),
        }
    }

    pub fn ended(self) -> Option<(Ms, &'a Ended)> {
        match self {
            Self::Open(Seat {
                life: Life::Ended { at, how },
                ..
            }) => Some((*at, how)),
            Self::Open(_) => None,
            Self::Settled(seat) => Some((seat.at, &seat.how)),
        }
    }

    pub fn quiet(self, now: Ms, limit: Ms) -> bool {
        self.stage().live()
            && self
                .heard()
                .is_some_and(|heard| now.saturating_sub(heard) > limit)
    }
}

impl Swarm {
    pub fn goal(&self) -> Option<&Goal> {
        match self {
            Self::Empty => None,
            Self::Open(open) => Some(&open.goal),
            Self::Closed(closed) => Some(&closed.goal),
        }
    }

    pub fn threads(&self) -> &[Thread] {
        match self {
            Self::Empty => &[],
            Self::Open(open) => &open.threads,
            Self::Closed(closed) => &closed.threads,
        }
    }

    pub fn profiles(&self) -> &[Profile] {
        match self {
            Self::Open(open) => &open.profiles,
            Self::Empty | Self::Closed(_) => &[],
        }
    }

    pub fn posts(&self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::Open(open) => open.posts,
            Self::Closed(closed) => closed.posts,
        }
    }

    pub fn span(&self) -> Option<(Ms, Ms)> {
        match self {
            Self::Empty => None,
            Self::Open(open) => Some((open.opened, open.heard)),
            Self::Closed(closed) => Some((closed.opened, closed.closed)),
        }
    }

    pub fn outcome(&self) -> Option<&str> {
        match self {
            Self::Closed(closed) => Some(&closed.outcome),
            Self::Empty | Self::Open(_) => None,
        }
    }

    pub fn seats(&self) -> impl ExactSizeIterator<Item = SeatView<'_>> + Clone {
        let (open, settled): (&[Seat], &[Settled]) = match self {
            Self::Empty => (&[], &[]),
            Self::Open(open) => (&open.seats, &[]),
            Self::Closed(closed) => (&[], &closed.seats),
        };
        Seats {
            open: open.iter(),
            settled: settled.iter(),
        }
    }

    pub fn seat(&self, name: &str) -> Option<SeatView<'_>> {
        self.seats().find(|seat| seat.name() == name)
    }

    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for seat in self.seats() {
            tally.count(seat.stage());
        }
        tally
    }

    pub fn rolls(&self) -> Vec<ThreadRoll<'_>> {
        self.threads()
            .iter()
            .map(|thread| {
                let mut tally = Tally::default();
                for seat in self.seats().filter(|seat| seat.thread() == thread.id) {
                    tally.count(seat.stage());
                }
                let state = if tally.live() > 0 {
                    ThreadState::Moving
                } else if tally.failed > 0 {
                    ThreadState::Failed
                } else if tally.seats > 0 && tally.ended() == tally.seats && tally.done > 0 {
                    ThreadState::Done
                } else {
                    ThreadState::Waiting
                };
                ThreadRoll {
                    thread,
                    tally,
                    state,
                }
            })
            .collect()
    }

    pub fn phase(&self, now: Ms, limit: Ms) -> Phase {
        let open = match self {
            Self::Empty => return Phase::Empty,
            Self::Closed(closed) => {
                let any =
                    |wanted: fn(&Ended) -> bool| closed.seats.iter().any(|seat| wanted(&seat.how));
                let failed = any(|how| matches!(how, Ended::Failed { .. }));
                let done = any(|how| matches!(how, Ended::Done { .. }));
                return if failed && !done {
                    Phase::Error
                } else {
                    Phase::Complete
                };
            }
            Self::Open(open) => open,
        };
        let tally = self.tally();
        if tally.seats == 0 {
            return Phase::Planning;
        }
        if tally.planned > 0 {
            let offered = open.seats.iter().all(|seat| {
                seat.life != Life::Planned
                    || seat.pick.as_ref().is_some_and(|pick| {
                        open.profiles.iter().any(|known| known.name == pick.profile)
                    })
            });
            return if offered {
                Phase::Preflight
            } else {
                Phase::Planning
            };
        }
        let silent = now.saturating_sub(open.heard) > limit;
        if tally.live() > 0 {
            let quiet = self
                .seats()
                .filter(|seat| seat.stage().live())
                .all(|seat| seat.quiet(now, limit));
            return if quiet {
                Phase::Stalled
            } else if tally.active > 0 {
                Phase::Active
            } else {
                Phase::Spawning
            };
        }
        if tally.cast == 0 && tally.failed > 0 {
            return Phase::Error;
        }
        if silent {
            return Phase::Stalled;
        }
        if tally.cast > 0 {
            Phase::Spawning
        } else {
            Phase::Active
        }
    }

    pub fn next_change(&self, now: Ms, limit: Ms) -> Option<Ms> {
        let Self::Open(open) = self else {
            return None;
        };
        self.seats()
            .filter(|seat| seat.stage().live())
            .filter_map(SeatView::heard)
            .chain(std::iter::once(open.heard))
            .map(|heard| heard.saturating_add(limit).saturating_add(1))
            .filter(|due| *due > now)
            .min()
    }
}

#[derive(Clone)]
struct Seats<'a> {
    open: std::slice::Iter<'a, Seat>,
    settled: std::slice::Iter<'a, Settled>,
}

impl<'a> Iterator for Seats<'a> {
    type Item = SeatView<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.open
            .next()
            .map(SeatView::Open)
            .or_else(|| self.settled.next().map(SeatView::Settled))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.open.len() + self.settled.len();
        (len, Some(len))
    }
}

impl ExactSizeIterator for Seats<'_> {}
