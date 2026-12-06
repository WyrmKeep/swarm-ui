use std::collections::BTreeMap;

use crate::event::{
    Actor, Event, Goal, Line, Ms, Offer, Pick, Plan, PlanFault, Profile, SeatSpec, Thread, Why,
};

pub const CLOSED: &str = "closed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub profile: String,
    pub model: String,
    pub at: Ms,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Done { run: Run, summary: String },
    Failed { run: Run, error: String },
    Cancelled { run: Option<Run>, reason: String },
}

impl Ended {
    pub fn run(&self) -> Option<&Run> {
        match self {
            Self::Done { run, .. } | Self::Failed { run, .. } => Some(run),
            Self::Cancelled { run, .. } => run.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Life {
    Planned,
    Cast { profile: String },
    Spawning { run: Run },
    Active { run: Run, seen: Ms, doing: String },
    Ended { at: Ms, how: Ended },
}

impl Life {
    pub fn started(&self) -> bool {
        !matches!(self, Self::Planned | Self::Cast { .. })
    }

    pub fn live(&self) -> bool {
        matches!(self, Self::Spawning { .. } | Self::Active { .. })
    }

    pub fn ended(&self) -> bool {
        matches!(self, Self::Ended { .. })
    }

    pub fn run(&self) -> Option<&Run> {
        match self {
            Self::Planned | Self::Cast { .. } => None,
            Self::Spawning { run } | Self::Active { run, .. } => Some(run),
            Self::Ended { how, .. } => how.run(),
        }
    }

    fn settle(self, at: Ms, reason: &str) -> (Ms, Ended) {
        match self {
            Self::Ended { at, how } => (at, how),
            Self::Planned | Self::Cast { .. } => (
                at,
                Ended::Cancelled {
                    run: None,
                    reason: reason.to_owned(),
                },
            ),
            Self::Spawning { run } | Self::Active { run, .. } => (
                at,
                Ended::Cancelled {
                    run: Some(run),
                    reason: reason.to_owned(),
                },
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub name: String,
    pub thread: String,
    pub task: String,
    pub needs: Vec<String>,
    pub pick: Option<Pick>,
    pub said: u32,
    pub life: Life,
}

impl Seat {
    fn planned(spec: &SeatSpec) -> Self {
        Self {
            name: spec.name.clone(),
            thread: spec.thread.clone(),
            task: spec.task.clone(),
            needs: spec.needs.clone(),
            pick: None,
            said: 0,
            life: Life::Planned,
        }
    }

    fn moved(mut self, spec: &SeatSpec, profiles: &[Profile]) -> Self {
        self.thread.clone_from(&spec.thread);
        self.task.clone_from(&spec.task);
        if self.life.started() {
            return self;
        }
        self.needs.clone_from(&spec.needs);
        let covers = |profile: &str| {
            profiles
                .iter()
                .find(|known| known.name == profile)
                .is_some_and(|known| known.covers(&self.needs))
        };
        if self
            .pick
            .as_ref()
            .is_some_and(|pick| !covers(&pick.profile))
        {
            self.pick = None;
        }
        if let Life::Cast { profile } = &self.life
            && !covers(profile)
        {
            self.life = Life::Planned;
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub name: String,
    pub thread: String,
    pub task: String,
    pub said: u32,
    pub at: Ms,
    pub how: Ended,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub goal: Goal,
    pub threads: Vec<Thread>,
    pub seats: Vec<Seat>,
    pub profiles: Vec<Profile>,
    pub opened: Ms,
    pub heard: Ms,
    pub led: Ms,
    pub posts: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed {
    pub goal: Goal,
    pub threads: Vec<Thread>,
    pub seats: Vec<Settled>,
    pub opened: Ms,
    pub closed: Ms,
    pub outcome: String,
    pub posts: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Swarm {
    #[default]
    Empty,
    Open(Open),
    Closed(Closed),
}

impl Swarm {
    pub fn apply(&mut self, line: &Line) -> Result<(), Why> {
        match (&mut *self, &line.e) {
            (Self::Closed(_), _) => Err(Why::Closed),
            (Self::Empty, Event::Plan(plan)) => {
                if line.by != Actor::Coordinator {
                    return Err(Why::Actor);
                }
                plan.check()?;
                *self = Self::Open(Open::begin(plan, line.t));
                Ok(())
            }
            (Self::Empty, _) => Err(Why::NotOpen),
            (Self::Open(_), Event::Close { outcome }) => {
                if !line.by.leads() {
                    return Err(Why::Actor);
                }
                let Self::Open(open) = std::mem::take(self) else {
                    return Err(Why::NotOpen);
                };
                *self = Self::Closed(open.close(line.t, outcome));
                Ok(())
            }
            (Self::Open(open), _) => open.apply(line),
        }
    }

    pub fn fold<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Self {
        let mut swarm = Self::Empty;
        for line in lines {
            let _ = swarm.apply(line);
        }
        swarm
    }
}

impl Open {
    fn begin(plan: &Plan, at: Ms) -> Self {
        Self {
            goal: plan.goal.clone(),
            threads: plan.threads.clone(),
            seats: plan.seats.iter().map(Seat::planned).collect(),
            profiles: Vec::new(),
            opened: at,
            heard: at,
            led: at,
            posts: 0,
        }
    }

    fn close(self, at: Ms, outcome: &str) -> Closed {
        let at = at.max(self.heard);
        Closed {
            goal: self.goal,
            threads: self.threads,
            seats: self
                .seats
                .into_iter()
                .map(|seat| {
                    let (ended, how) = seat.life.settle(at, CLOSED);
                    Settled {
                        name: seat.name,
                        thread: seat.thread,
                        task: seat.task,
                        said: seat.said,
                        at: ended,
                        how,
                    }
                })
                .collect(),
            opened: self.opened,
            closed: at,
            outcome: outcome.to_owned(),
            posts: self.posts,
        }
    }

    fn apply(&mut self, line: &Line) -> Result<(), Why> {
        let at = line.t.max(self.heard);
        match (&line.by, &line.e) {
            (Actor::Coordinator, Event::Plan(plan)) => self.replan(plan)?,
            (Actor::Coordinator, Event::Offer(offer)) => self.offer(offer)?,
            (Actor::User, Event::Confirm { cast }) => self.confirm(cast)?,
            (
                Actor::Coordinator,
                Event::Spawn {
                    seat,
                    profile,
                    model,
                },
            ) => self.spawn(seat, profile, model, at)?,
            (Actor::Seat(name), Event::Note { text, .. }) => self.note(name, text, at)?,
            (by, Event::Post { to, .. }) => self.post(by, to, at)?,
            (Actor::Seat(name), Event::Done { summary }) => {
                self.end(name, at, |run| Ended::Done {
                    run,
                    summary: summary.clone(),
                })?
            }
            (Actor::Seat(name), Event::Fail { error }) => {
                self.end(name, at, |run| Ended::Failed {
                    run,
                    error: error.clone(),
                })?
            }
            (Actor::User | Actor::Coordinator, Event::Cancel { seat, reason }) => {
                self.cancel(seat, reason, at)?;
            }
            _ => return Err(Why::Actor),
        }
        self.heard = at;
        if line.by == Actor::Coordinator {
            self.led = at;
        }
        Ok(())
    }

    fn seat(&self, name: &str) -> Result<&Seat, Why> {
        self.seats
            .iter()
            .find(|seat| seat.name == name)
            .ok_or(Why::UnknownSeat)
    }

    fn seat_mut(&mut self, name: &str) -> Result<&mut Seat, Why> {
        self.seats
            .iter_mut()
            .find(|seat| seat.name == name)
            .ok_or(Why::UnknownSeat)
    }

    fn profile(&self, name: &str) -> Result<&Profile, Why> {
        self.profiles
            .iter()
            .find(|profile| profile.name == name)
            .ok_or(Why::UnknownProfile)
    }

    fn replan(&mut self, plan: &Plan) -> Result<(), Why> {
        plan.check()?;
        let stranded = self.seats.iter().any(|seat| {
            let thread = plan
                .seats
                .iter()
                .find(|spec| spec.name == seat.name)
                .map_or(&seat.thread, |spec| &spec.thread);
            seat.life.started() && !plan.threads.iter().any(|known| &known.id == thread)
        });
        if stranded {
            return Err(Why::Plan(PlanFault::Strands));
        }
        let mut old: Vec<Option<Seat>> = std::mem::take(&mut self.seats)
            .into_iter()
            .map(Some)
            .collect();
        let mut seats = Vec::with_capacity(plan.seats.len() + old.len());
        for spec in &plan.seats {
            let was = old
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|seat| seat.name == spec.name))
                .and_then(Option::take);
            seats.push(match was {
                Some(seat) => seat.moved(spec, &self.profiles),
                None => Seat::planned(spec),
            });
        }
        seats.extend(old.into_iter().flatten().filter(|seat| seat.life.started()));
        self.goal.clone_from(&plan.goal);
        self.threads.clone_from(&plan.threads);
        self.seats = seats;
        Ok(())
    }

    fn offer(&mut self, offer: &Offer) -> Result<(), Why> {
        for (at, profile) in offer.profiles.iter().enumerate() {
            if offer.profiles[..at]
                .iter()
                .any(|seen| seen.name == profile.name)
            {
                return Err(Why::DuplicateProfile);
            }
        }
        for (name, pick) in &offer.picks {
            let seat = self.seat(name)?;
            let profile = offer
                .profiles
                .iter()
                .find(|profile| profile.name == pick.profile)
                .ok_or(Why::UnknownProfile)?;
            if !profile.covers(&seat.needs) {
                return Err(Why::MissingTool);
            }
        }
        self.profiles.clone_from(&offer.profiles);
        for seat in &mut self.seats {
            if let Some(pick) = offer.picks.get(&seat.name) {
                seat.pick = Some(pick.clone());
            }
        }
        Ok(())
    }

    fn confirm(&mut self, cast: &BTreeMap<String, String>) -> Result<(), Why> {
        if cast.is_empty() {
            return Err(Why::Nothing);
        }
        for (name, profile) in cast {
            let seat = self.seat(name)?;
            if seat.life.started() {
                return Err(Why::Started);
            }
            if !self.profile(profile)?.covers(&seat.needs) {
                return Err(Why::MissingTool);
            }
        }
        for seat in &mut self.seats {
            if let Some(profile) = cast.get(&seat.name) {
                seat.life = Life::Cast {
                    profile: profile.clone(),
                };
            }
        }
        Ok(())
    }

    fn spawn(&mut self, name: &str, profile: &str, model: &str, at: Ms) -> Result<(), Why> {
        let seat = self.seat_mut(name)?;
        match &seat.life {
            Life::Planned => Err(Why::NotCast),
            Life::Cast { profile: cast } if cast != profile => Err(Why::WrongProfile),
            Life::Cast { .. } => {
                seat.life = Life::Spawning {
                    run: Run {
                        profile: profile.to_owned(),
                        model: model.to_owned(),
                        at,
                    },
                };
                Ok(())
            }
            Life::Spawning { .. } | Life::Active { .. } => Err(Why::Started),
            Life::Ended { .. } => Err(Why::Ended),
        }
    }

    fn wake(seat: &mut Seat, at: Ms, doing: Option<&str>) -> Result<(), Why> {
        match std::mem::replace(&mut seat.life, Life::Planned) {
            Life::Spawning { run } => {
                seat.life = Life::Active {
                    run,
                    seen: at,
                    doing: doing.unwrap_or_default().to_owned(),
                };
                Ok(())
            }
            Life::Active {
                run, doing: was, ..
            } => {
                seat.life = Life::Active {
                    run,
                    seen: at,
                    doing: doing.map_or(was, str::to_owned),
                };
                Ok(())
            }
            other => {
                seat.life = other;
                Err(Why::NotLive)
            }
        }
    }

    fn note(&mut self, name: &str, text: &str, at: Ms) -> Result<(), Why> {
        Self::wake(self.seat_mut(name)?, at, Some(text))
    }

    fn post(&mut self, by: &Actor, to: &Actor, at: Ms) -> Result<(), Why> {
        if let Actor::Seat(name) = to {
            self.seat(name)?;
        }
        if let Actor::Seat(name) = by {
            let seat = self.seat_mut(name)?;
            Self::wake(seat, at, None)?;
            seat.said += 1;
        }
        self.posts += 1;
        Ok(())
    }

    fn end(&mut self, name: &str, at: Ms, how: impl FnOnce(Run) -> Ended) -> Result<(), Why> {
        let seat = self.seat_mut(name)?;
        match std::mem::replace(&mut seat.life, Life::Planned) {
            Life::Spawning { run } | Life::Active { run, .. } => {
                seat.life = Life::Ended { at, how: how(run) };
                Ok(())
            }
            other => {
                seat.life = other;
                Err(Why::NotLive)
            }
        }
    }

    fn cancel(&mut self, name: &str, reason: &str, at: Ms) -> Result<(), Why> {
        let seat = self.seat_mut(name)?;
        if seat.life.ended() {
            return Err(Why::Ended);
        }
        let (at, how) = std::mem::replace(&mut seat.life, Life::Planned).settle(at, reason);
        seat.life = Life::Ended { at, how };
        Ok(())
    }
}
