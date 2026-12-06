use std::collections::BTreeMap;

use crate::event::{Actor, Event, Goal, Line, Ms, Offer, Pick, Plan, Profile, SeatSpec, Thread};
use crate::fold::{Life, Swarm};

pub const SEATS: [&str; 5] = ["ada", "bo", "cy", "dee", "eli"];
pub const THREADS: [&str; 3] = ["x", "y", "z"];
pub const PROFILES: [&str; 3] = ["swift", "careful", "reader"];
pub const GHOST: &str = "ghost";
const TOOLS: [&str; 3] = ["read", "edit", "web_search"];

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn roll(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.roll() % (bound.max(1) as u64)).unwrap_or(0)
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

pub fn profiles() -> Vec<Profile> {
    vec![
        Profile {
            name: "swift".into(),
            model: "lab/swift-1".into(),
            tools: None,
            about: "Fast general worker.".into(),
        },
        Profile {
            name: "careful".into(),
            model: "lab/careful-2".into(),
            tools: Some(TOOLS.iter().map(|tool| (*tool).to_owned()).collect()),
            about: "Slow and exact.".into(),
        },
        Profile {
            name: "reader".into(),
            model: "lab/reader-1".into(),
            tools: Some(vec!["read".into()]),
            about: "Read-only.".into(),
        },
    ]
}

#[derive(Clone, Debug)]
pub struct Chaos {
    pub rng: Rng,
    pub clock: Ms,
    pub unruly: usize,
    pub closes: bool,
    pub spawns: bool,
    pub replans: usize,
}

impl Chaos {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            clock: 1_765_000_000_000,
            unruly: 30,
            closes: true,
            spawns: true,
            replans: 4,
        }
    }

    fn plan(&mut self) -> Plan {
        let threads = 1 + self.rng.below(THREADS.len());
        let mut specs: Vec<SeatSpec> = Vec::new();
        for _ in 0..self.rng.below(SEATS.len() + 1) {
            let pool = if self.rng.chance(3) {
                &THREADS[..]
            } else {
                &THREADS[..threads]
            };
            let seat = SeatSpec {
                name: (*self.rng.pick(&SEATS)).to_owned(),
                thread: (*self.rng.pick(pool)).to_owned(),
                task: "A piece of the work".into(),
                needs: if self.rng.chance(40) {
                    vec!["edit".into()]
                } else {
                    Vec::new()
                },
            };
            if self.rng.chance(3) || !specs.iter().any(|seen| seen.name == seat.name) {
                specs.push(seat);
            }
        }
        Plan {
            goal: Goal {
                title: if self.rng.chance(4) {
                    String::new()
                } else {
                    "Ship the parser".into()
                },
                line: "Audit, fix, verify.".into(),
            },
            threads: THREADS[..threads]
                .iter()
                .map(|id| Thread {
                    id: (*id).to_owned(),
                    title: format!("Thread {id}"),
                    goal: String::new(),
                })
                .collect(),
            seats: specs,
        }
    }

    fn any_seat(&mut self) -> String {
        if self.rng.chance(6) {
            GHOST.to_owned()
        } else {
            (*self.rng.pick(&SEATS)).to_owned()
        }
    }

    fn any_actor(&mut self) -> Actor {
        match self.rng.below(4) {
            0 => Actor::User,
            1 => Actor::Coordinator,
            _ => Actor::Seat(self.any_seat()),
        }
    }

    fn wild(&mut self) -> (Actor, Event) {
        let by = self.any_actor();
        let event = match self.rng.below(30) {
            0..=2 => Event::Plan(self.plan()),
            3..=5 => Event::Offer(Offer {
                profiles: profiles(),
                picks: BTreeMap::from([(
                    self.any_seat(),
                    Pick {
                        profile: (*self.rng.pick(&PROFILES)).to_owned(),
                        why: String::new(),
                    },
                )]),
            }),
            6..=8 => Event::Confirm {
                cast: BTreeMap::from([(self.any_seat(), (*self.rng.pick(&PROFILES)).to_owned())]),
            },
            9..=11 => Event::Spawn {
                seat: self.any_seat(),
                profile: (*self.rng.pick(&PROFILES)).to_owned(),
                model: String::new(),
            },
            12..=15 => Event::Note {
                text: "Reading the tests".into(),
                tool: None,
            },
            16..=19 => Event::Post {
                to: self.any_actor(),
                body: "A word".into(),
            },
            20..=22 => Event::Done {
                summary: "It works".into(),
            },
            23..=24 => Event::Fail {
                error: "It broke".into(),
            },
            25..=28 => Event::Cancel {
                seat: self.any_seat(),
                reason: String::new(),
            },
            _ if self.closes => Event::Close {
                outcome: String::new(),
            },
            _ => Event::Note {
                text: "Still here".into(),
                tool: None,
            },
        };
        (by, event)
    }

    fn sensible(&mut self, swarm: &Swarm) -> (Actor, Event) {
        let Swarm::Open(open) = swarm else {
            return (Actor::Coordinator, Event::Plan(self.plan()));
        };
        let settled = open.seats.iter().all(|seat| seat.life.ended());
        if open.seats.is_empty()
            || self.rng.chance(self.replans)
            || (settled && self.rng.chance(self.replans * 6))
        {
            return (Actor::Coordinator, Event::Plan(self.plan()));
        }
        if self.closes && (self.rng.below(400) == 0 || (settled && self.rng.chance(2))) {
            return (
                Actor::Coordinator,
                Event::Close {
                    outcome: "Done.".into(),
                },
            );
        }
        let seat = self.rng.pick(&open.seats);
        let name = seat.name.clone();
        let fits = |profile: &&str| {
            profiles()
                .iter()
                .any(|known| known.name == **profile && known.covers(&seat.needs))
        };
        let fitting: Vec<&str> = PROFILES.iter().copied().filter(|p| fits(p)).collect();
        match &seat.life {
            Life::Planned if seat.pick.is_none() => (
                Actor::Coordinator,
                Event::Offer(Offer {
                    profiles: profiles(),
                    picks: open
                        .seats
                        .iter()
                        .filter(|seat| !seat.life.started())
                        .map(|seat| {
                            let profile = if seat.needs.is_empty() {
                                *self.rng.pick(&PROFILES)
                            } else {
                                *self.rng.pick(&PROFILES[..2])
                            };
                            (
                                seat.name.clone(),
                                Pick {
                                    profile: profile.to_owned(),
                                    why: "Fits the task.".into(),
                                },
                            )
                        })
                        .collect(),
                }),
            ),
            Life::Planned => (
                Actor::User,
                Event::Confirm {
                    cast: open
                        .seats
                        .iter()
                        .filter(|seat| !seat.life.started())
                        .filter_map(|seat| {
                            seat.pick
                                .as_ref()
                                .map(|pick| (seat.name.clone(), pick.profile.clone()))
                        })
                        .collect(),
                },
            ),
            Life::Cast { .. } if !self.spawns => (
                Actor::Coordinator,
                Event::Post {
                    to: Actor::Seat(name),
                    body: "You are next.".into(),
                },
            ),
            Life::Cast { profile } => (
                Actor::Coordinator,
                Event::Spawn {
                    seat: name,
                    profile: if self.rng.chance(8) {
                        (*self.rng.pick(&fitting)).to_owned()
                    } else {
                        profile.clone()
                    },
                    model: "lab/model".into(),
                },
            ),
            Life::Spawning { .. } | Life::Active { .. } => match self.rng.below(30) {
                0 => (
                    Actor::Seat(name),
                    Event::Done {
                        summary: "Passed.".into(),
                    },
                ),
                1 => (
                    Actor::Seat(name),
                    Event::Fail {
                        error: "Exit 1.".into(),
                    },
                ),
                2 => (
                    Actor::User,
                    Event::Cancel {
                        seat: name,
                        reason: "Not needed.".into(),
                    },
                ),
                3..=8 => (
                    Actor::Seat(name),
                    Event::Post {
                        to: Actor::Coordinator,
                        body: "Halfway there.".into(),
                    },
                ),
                9..=11 => (
                    Actor::Coordinator,
                    Event::Post {
                        to: Actor::Seat(name),
                        body: "Keep going.".into(),
                    },
                ),
                _ => (
                    Actor::Seat(name),
                    Event::Note {
                        text: "Editing parser.rs".into(),
                        tool: None,
                    },
                ),
            },
            Life::Ended { .. } => (
                Actor::Coordinator,
                Event::Post {
                    to: Actor::User,
                    body: "One seat ended.".into(),
                },
            ),
        }
    }

    pub fn line(&mut self, swarm: &Swarm) -> Line {
        self.clock += 1 + self.rng.below(900) as Ms;
        let (by, e) = if self.rng.chance(self.unruly) {
            self.wild()
        } else {
            self.sensible(swarm)
        };
        Line {
            t: self.clock,
            by,
            e,
        }
    }

    pub fn tape(&mut self, lines: usize) -> Vec<Line> {
        let mut swarm = Swarm::Empty;
        (0..lines)
            .map(|_| {
                let line = self.line(&swarm);
                let _ = swarm.apply(&line);
                line
            })
            .collect()
    }
}
