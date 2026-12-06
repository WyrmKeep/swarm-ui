use std::collections::BTreeMap;

use crate::event::{
    Actor, Checked, Event, Goal, Line, Ms, Offer, Pick, Plan, PlanFault, Profile, SeatSpec, Thread,
    Usage, Why, named, overlap,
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
    Done {
        run: Run,
        summary: String,
        check: Option<Checked>,
    },
    Failed {
        run: Run,
        error: String,
    },
    Cancelled {
        run: Option<Run>,
        reason: String,
    },
}

impl Ended {
    pub fn run(&self) -> Option<&Run> {
        match self {
            Self::Done { run, .. } | Self::Failed { run, .. } => Some(run),
            Self::Cancelled { run, .. } => run.as_ref(),
        }
    }

    pub fn done(&self) -> bool {
        matches!(self, Self::Done { .. })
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

    pub fn done(&self) -> bool {
        matches!(self, Self::Ended { how, .. } if how.done())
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
    pub after: Vec<String>,
    pub owns: Vec<String>,
    pub check: String,
    pub pick: Option<Pick>,
    pub said: u32,
    pub usage: Usage,
    pub life: Life,
}

impl Seat {
    fn planned(spec: &SeatSpec) -> Self {
        Self {
            name: spec.name.clone(),
            thread: spec.thread.clone(),
            task: spec.task.clone(),
            needs: spec.needs.clone(),
            after: spec.after.clone(),
            owns: spec.owns.clone(),
            check: spec.check.clone(),
            pick: None,
            said: 0,
            usage: Usage::default(),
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
        self.after.clone_from(&spec.after);
        self.owns.clone_from(&spec.owns);
        self.check.clone_from(&spec.check);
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

struct Fit<'a> {
    name: &'a str,
    after: &'a [String],
    owns: &'a [String],
    ended: bool,
}

impl<'a> Fit<'a> {
    fn kept(seat: &'a Seat) -> Self {
        Self {
            name: &seat.name,
            after: &seat.after,
            owns: &seat.owns,
            ended: seat.life.ended(),
        }
    }

    fn planned(spec: &'a SeatSpec) -> Self {
        Self {
            name: &spec.name,
            after: &spec.after,
            owns: &spec.owns,
            ended: false,
        }
    }

    fn collides(&self, other: &Self) -> bool {
        self.owns
            .iter()
            .any(|mine| other.owns.iter().any(|theirs| overlap(mine, theirs)))
    }

    fn follows(&self, other: &Self) -> bool {
        self.after.iter().any(|name| name == other.name)
    }
}

fn fits(seats: &[Fit<'_>]) -> Result<(), Why> {
    let fault = |fault| Err(Why::Plan(fault));
    let place = |name: &String| seats.iter().position(|seat| seat.name == name);
    if seats
        .iter()
        .flat_map(|seat| seat.after)
        .any(|name| place(name).is_none())
    {
        return fault(PlanFault::UnknownAfter);
    }
    let mut free = vec![false; seats.len()];
    loop {
        let mut grew = false;
        for (at, seat) in seats.iter().enumerate() {
            let ready = seat
                .after
                .iter()
                .all(|name| place(name).is_some_and(|dep| free[dep]));
            if ready && !free[at] {
                free[at] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    if free.contains(&false) {
        return fault(PlanFault::Loops);
    }
    for (at, seat) in seats.iter().enumerate() {
        if seat.ended {
            continue;
        }
        let apart = |other: &Fit<'_>| {
            other.ended || !seat.collides(other) || seat.follows(other) || other.follows(seat)
        };
        if !seats[..at].iter().all(apart) {
            return fault(PlanFault::Collides);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub name: String,
    pub thread: String,
    pub task: String,
    pub after: Vec<String>,
    pub owns: Vec<String>,
    pub check: String,
    pub said: u32,
    pub usage: Usage,
    pub at: Ms,
    pub how: Ended,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub key: String,
    pub by: Actor,
    pub text: String,
    pub at: Ms,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub goal: Goal,
    pub threads: Vec<Thread>,
    pub seats: Vec<Seat>,
    pub profiles: Vec<Profile>,
    pub decisions: Vec<Decision>,
    pub budget: u64,
    pub lead: Usage,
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
    pub decisions: Vec<Decision>,
    pub budget: u64,
    pub lead: Usage,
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
                *self = Self::Open(Open::begin(plan, line.t)?);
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
    fn begin(plan: &Plan, at: Ms) -> Result<Self, Why> {
        let fit: Vec<Fit<'_>> = plan.seats.iter().map(Fit::planned).collect();
        fits(&fit)?;
        let seats: Vec<Seat> = plan.seats.iter().map(Seat::planned).collect();
        Ok(Self {
            goal: plan.goal.clone(),
            threads: plan.threads.clone(),
            seats,
            profiles: Vec::new(),
            decisions: Vec::new(),
            budget: 0,
            lead: Usage::default(),
            opened: at,
            heard: at,
            led: at,
            posts: 0,
        })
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
                        after: seat.after,
                        owns: seat.owns,
                        check: seat.check,
                        said: seat.said,
                        usage: seat.usage,
                        at: ended,
                        how,
                    }
                })
                .collect(),
            decisions: self.decisions,
            budget: self.budget,
            lead: self.lead,
            opened: self.opened,
            closed: at,
            outcome: outcome.to_owned(),
            posts: self.posts,
        }
    }

    pub fn spent(&self) -> u64 {
        self.seats.iter().fold(self.lead.micros, |sum, seat| {
            sum.saturating_add(seat.usage.micros)
        })
    }

    pub fn broke(&self) -> bool {
        self.budget > 0 && self.spent() >= self.budget
    }

    fn apply(&mut self, line: &Line) -> Result<(), Why> {
        let at = line.t.max(self.heard);
        match (&line.by, &line.e) {
            (Actor::Coordinator, Event::Plan(plan)) => self.replan(plan)?,
            (Actor::Coordinator, Event::Offer(offer)) => self.offer(offer)?,
            (Actor::User, Event::Confirm { cast, budget }) => self.confirm(cast, *budget)?,
            (
                Actor::Coordinator,
                Event::Spawn {
                    seat,
                    profile,
                    model,
                },
            ) => self.spawn(seat, profile, model, at)?,
            (Actor::Seat(name), Event::Note { text, usage, .. }) => {
                self.note(name, text, *usage, at)?;
            }
            (Actor::Coordinator, Event::Note { usage, .. }) => {
                if let Some(usage) = usage {
                    self.lead = *usage;
                }
            }
            (by, Event::Post { to, .. }) => self.post(by, to, at)?,
            (by, Event::Decide { key, text }) => self.decide(by, key, text, at)?,
            (
                Actor::Seat(name),
                Event::Done {
                    summary,
                    check,
                    usage,
                },
            ) => self.done(name, summary, *check, *usage, at)?,
            (Actor::Seat(name), Event::Fail { error, usage }) => {
                self.end(name, at, *usage, |run| Ended::Failed {
                    run,
                    error: error.clone(),
                })?;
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

    fn finished(&self, name: &str) -> bool {
        self.seat(name).is_ok_and(|seat| seat.life.done())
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
        let known = |name: &str| self.seats.iter().find(|seat| seat.name == name);
        let listed = |name: &str| plan.seats.iter().any(|spec| spec.name == name);
        let fit: Vec<Fit<'_>> = plan
            .seats
            .iter()
            .map(|spec| match known(&spec.name) {
                Some(seat) if seat.life.started() => Fit::kept(seat),
                _ => Fit::planned(spec),
            })
            .chain(
                self.seats
                    .iter()
                    .filter(|seat| seat.life.started() && !listed(&seat.name))
                    .map(Fit::kept),
            )
            .collect();
        fits(&fit)?;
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

    fn confirm(&mut self, cast: &BTreeMap<String, String>, budget: Option<u64>) -> Result<(), Why> {
        if cast.is_empty() && budget.is_none() {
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
        if let Some(budget) = budget {
            self.budget = budget;
        }
        Ok(())
    }

    fn spawn(&mut self, name: &str, profile: &str, model: &str, at: Ms) -> Result<(), Why> {
        let seat = self.seat(name)?;
        match &seat.life {
            Life::Planned => return Err(Why::NotCast),
            Life::Cast { profile: cast } if cast != profile => return Err(Why::WrongProfile),
            Life::Cast { .. } => {}
            Life::Spawning { .. } | Life::Active { .. } => return Err(Why::Started),
            Life::Ended { .. } => return Err(Why::Ended),
        }
        if !seat.after.iter().all(|dep| self.finished(dep)) {
            return Err(Why::Waits);
        }
        if self.broke() {
            return Err(Why::Spent);
        }
        self.seat_mut(name)?.life = Life::Spawning {
            run: Run {
                profile: profile.to_owned(),
                model: model.to_owned(),
                at,
            },
        };
        Ok(())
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

    fn note(&mut self, name: &str, text: &str, usage: Option<Usage>, at: Ms) -> Result<(), Why> {
        let seat = self.seat_mut(name)?;
        Self::wake(seat, at, Some(text))?;
        if let Some(usage) = usage {
            seat.usage = usage;
        }
        Ok(())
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

    fn decide(&mut self, by: &Actor, key: &str, text: &str, at: Ms) -> Result<(), Why> {
        if !named(key) {
            return Err(Why::BadKey);
        }
        if text.trim().is_empty() {
            return Err(Why::Nothing);
        }
        if let Actor::Seat(name) = by {
            Self::wake(self.seat_mut(name)?, at, None)?;
        }
        let decision = Decision {
            key: key.to_owned(),
            by: by.clone(),
            text: text.to_owned(),
            at,
        };
        match self.decisions.iter_mut().find(|known| known.key == key) {
            Some(known) => *known = decision,
            None => self.decisions.push(decision),
        }
        Ok(())
    }

    fn done(
        &mut self,
        name: &str,
        summary: &str,
        check: Option<Checked>,
        usage: Option<Usage>,
        at: Ms,
    ) -> Result<(), Why> {
        let seat = self.seat(name)?;
        let proved = check.is_some_and(|check| check.passed());
        if seat.life.live() && !seat.check.is_empty() && !proved {
            return Err(Why::Unchecked);
        }
        self.end(name, at, usage, |run| Ended::Done {
            run,
            summary: summary.to_owned(),
            check,
        })
    }

    fn end(
        &mut self,
        name: &str,
        at: Ms,
        usage: Option<Usage>,
        how: impl FnOnce(Run) -> Ended,
    ) -> Result<(), Why> {
        let seat = self.seat_mut(name)?;
        match std::mem::replace(&mut seat.life, Life::Planned) {
            Life::Spawning { run } | Life::Active { run, .. } => {
                seat.life = Life::Ended { at, how: how(run) };
                if let Some(usage) = usage {
                    seat.usage = usage;
                }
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
