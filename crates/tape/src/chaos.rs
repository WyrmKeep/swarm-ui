use std::collections::BTreeMap;

use crate::event::{
    Actor, Checked, Event, Goal, Line, Ms, Offer, Pick, Plan, Profile, SeatSpec, Thread, Usage,
    overlap,
};
use crate::fold::{Life, Swarm};

pub const SEATS: [&str; 5] = ["ada", "bo", "cy", "dee", "eli"];
pub const THREADS: [&str; 3] = ["x", "y", "z"];
pub const PROFILES: [&str; 3] = ["swift", "careful", "reader"];
pub const GHOST: &str = "ghost";
pub const PATHS: [&str; 6] = [
    "src/",
    "src/lexer.rs",
    "src/parser/",
    "src/parser/errors.rs",
    "docs/guide.md",
    "tests/",
];
pub const KEYS: [&str; 3] = ["token-span", "error-shape", "bad key"];
const TOOLS: [&str; 3] = ["read", "edit", "web_search"];
const BAD_PATHS: [&str; 3] = ["/etc/passwd", "../outside", "src/./here"];
const CHECK: &str = "cargo test";
const COST: usize = 40;
const BUDGETS: [u64; 4] = [0, 60, 120, 400];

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
            typical: None,
        },
        Profile {
            name: "careful".into(),
            model: "lab/careful-2".into(),
            tools: Some(TOOLS.iter().map(|tool| (*tool).to_owned()).collect()),
            about: "Slow and exact.".into(),
            typical: None,
        },
        Profile {
            name: "reader".into(),
            model: "lab/reader-1".into(),
            tools: Some(vec!["read".into()]),
            about: "Read-only.".into(),
            typical: None,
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

    fn usage(&mut self) -> Option<Usage> {
        self.rng.chance(45).then(|| Usage {
            input: 900,
            output: 120,
            cache_read: 0,
            cache_write: 0,
            micros: self.rng.below(COST) as u64,
        })
    }

    fn after(&mut self, earlier: &[SeatSpec]) -> Vec<String> {
        if self.rng.chance(3) {
            return vec![self.any_seat()];
        }
        if earlier.is_empty() || !self.rng.chance(30) {
            return Vec::new();
        }
        vec![self.rng.pick(earlier).name.clone()]
    }

    fn owns(&mut self, after: &[String], earlier: &[SeatSpec]) -> Vec<String> {
        if self.rng.chance(2) {
            return vec![(*self.rng.pick(&BAD_PATHS)).to_owned()];
        }
        if !self.rng.chance(45) {
            return Vec::new();
        }
        let clash = self.rng.chance(5);
        let taken = |path: &str| {
            earlier
                .iter()
                .filter(|seen| !after.contains(&seen.name))
                .flat_map(|seen| &seen.owns)
                .any(|theirs| overlap(path, theirs))
        };
        let open: Vec<&str> = PATHS
            .iter()
            .copied()
            .filter(|path| clash || !taken(path))
            .collect();
        if open.is_empty() {
            return Vec::new();
        }
        vec![(*self.rng.pick(&open)).to_owned()]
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
            let after = self.after(&specs);
            let owns = self.owns(&after, &specs);
            let seat = SeatSpec {
                name: (*self.rng.pick(&SEATS)).to_owned(),
                thread: (*self.rng.pick(pool)).to_owned(),
                task: "A piece of the work".into(),
                needs: if self.rng.chance(40) {
                    vec!["edit".into()]
                } else {
                    Vec::new()
                },
                after,
                owns,
                check: if self.rng.chance(30) {
                    CHECK.into()
                } else {
                    String::new()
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

    fn decide(&mut self) -> Event {
        Event::Decide {
            key: (*self.rng.pick(&KEYS)).to_owned(),
            text: if self.rng.chance(8) {
                " ".into()
            } else {
                "Tokens carry a span.".into()
            },
        }
    }

    fn passed(&mut self, wanted: bool) -> Option<Checked> {
        let exit = i32::from(!self.rng.chance(85));
        (wanted || self.rng.chance(10)).then_some(Checked { exit, ms: 40 })
    }

    fn wild(&mut self) -> (Actor, Event) {
        let by = self.any_actor();
        let event = match self.rng.below(34) {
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
                budget: None,
            },
            9..=11 => Event::Spawn {
                seat: self.any_seat(),
                profile: (*self.rng.pick(&PROFILES)).to_owned(),
                model: String::new(),
            },
            12..=15 => Event::Note {
                text: "Reading the tests".into(),
                tool: None,
                usage: self.usage(),
            },
            16..=19 => Event::Post {
                to: self.any_actor(),
                body: "A word".into(),
            },
            20..=22 => Event::Done {
                summary: "It works".into(),
                check: self.passed(false),
                usage: self.usage(),
            },
            23..=24 => Event::Fail {
                error: "It broke".into(),
                usage: self.usage(),
            },
            25..=28 => Event::Cancel {
                seat: self.any_seat(),
                reason: String::new(),
            },
            29..=31 => self.decide(),
            32 => Event::Confirm {
                cast: BTreeMap::new(),
                budget: self.rng.chance(70).then(|| *self.rng.pick(&BUDGETS)),
            },
            _ if self.closes => Event::Close {
                outcome: String::new(),
            },
            _ => Event::Note {
                text: "Still here".into(),
                tool: None,
                usage: None,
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
        if open.broke() && self.rng.chance(35) {
            return (
                Actor::User,
                Event::Confirm {
                    cast: BTreeMap::new(),
                    budget: Some(open.spent() + *self.rng.pick(&BUDGETS)),
                },
            );
        }
        if self.rng.chance(3) {
            return (
                Actor::Coordinator,
                Event::Note {
                    text: "Reviewing a result".into(),
                    tool: Some("read".into()),
                    usage: self.usage(),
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
                    budget: self.rng.chance(12).then(|| *self.rng.pick(&BUDGETS)),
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
                0..=1 => (
                    Actor::Seat(name),
                    Event::Done {
                        summary: "Passed.".into(),
                        check: self.passed(!seat.check.is_empty()),
                        usage: self.usage(),
                    },
                ),
                2 => (
                    Actor::Seat(name),
                    Event::Fail {
                        error: "Exit 1.".into(),
                        usage: self.usage(),
                    },
                ),
                3 => (
                    Actor::User,
                    Event::Cancel {
                        seat: name,
                        reason: "Not needed.".into(),
                    },
                ),
                4..=8 => (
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
                12 => (Actor::Seat(name), self.decide()),
                _ => (
                    Actor::Seat(name),
                    Event::Note {
                        text: "Editing parser.rs".into(),
                        tool: None,
                        usage: self.usage(),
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
