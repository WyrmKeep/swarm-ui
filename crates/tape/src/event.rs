use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

pub type Ms = u64;

pub const USER: &str = "user";
pub const COORDINATOR: &str = "coordinator";
pub const NAME_LIMIT: usize = 32;
const TYPICAL_LINE: usize = 160;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Actor {
    User,
    Coordinator,
    Seat(String),
}

impl Actor {
    pub fn as_str(&self) -> &str {
        match self {
            Self::User => USER,
            Self::Coordinator => COORDINATOR,
            Self::Seat(name) => name,
        }
    }

    pub fn leads(&self) -> bool {
        matches!(self, Self::User | Self::Coordinator)
    }
}

impl From<String> for Actor {
    fn from(name: String) -> Self {
        match name.as_str() {
            USER => Self::User,
            COORDINATOR => Self::Coordinator,
            _ => Self::Seat(name),
        }
    }
}

impl From<&str> for Actor {
    fn from(name: &str) -> Self {
        Self::from(name.to_owned())
    }
}

impl From<Actor> for String {
    fn from(actor: Actor) -> Self {
        match actor {
            Actor::User => USER.to_owned(),
            Actor::Coordinator => COORDINATOR.to_owned(),
            Actor::Seat(name) => name,
        }
    }
}

impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub t: Ms,
    pub by: Actor,
    pub e: Event,
}

impl Line {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        if serde_json::to_writer(&mut *out, self).is_ok() {
            out.push(b'\n');
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(TYPICAL_LINE);
        self.write(&mut out);
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Plan(Plan),
    Offer(Offer),
    Confirm {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        cast: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        budget: Option<u64>,
    },
    Spawn {
        seat: String,
        profile: String,
        #[serde(default)]
        model: String,
    },
    Note {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<Usage>,
    },
    Post {
        to: Actor,
        body: String,
    },
    Decide {
        key: String,
        text: String,
    },
    Done {
        #[serde(default)]
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        check: Option<Checked>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<Usage>,
    },
    Fail {
        #[serde(default)]
        error: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<Usage>,
    },
    Cancel {
        seat: String,
        #[serde(default)]
        reason: String,
    },
    Close {
        #[serde(default)]
        outcome: String,
    },
}

impl Event {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Plan(_) => "plan",
            Self::Offer(_) => "offer",
            Self::Confirm { .. } => "confirm",
            Self::Spawn { .. } => "spawn",
            Self::Note { .. } => "note",
            Self::Post { .. } => "post",
            Self::Decide { .. } => "decide",
            Self::Done { .. } => "done",
            Self::Fail { .. } => "fail",
            Self::Cancel { .. } => "cancel",
            Self::Close { .. } => "close",
        }
    }

    pub fn beats(&self) -> bool {
        !matches!(self, Self::Note { .. })
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn zero(count: &u64) -> bool {
    *count == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    #[serde(default, skip_serializing_if = "zero")]
    pub input: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub output: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub cache_read: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub cache_write: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub micros: u64,
}

impl Usage {
    pub fn tokens(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checked {
    pub exit: i32,
    #[serde(default, skip_serializing_if = "zero")]
    pub ms: Ms,
}

impl Checked {
    pub fn passed(&self) -> bool {
        self.exit == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typical {
    pub micros: u64,
    #[serde(default)]
    pub seats: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub title: String,
    #[serde(default)]
    pub line: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub goal: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatSpec {
    pub name: String,
    pub thread: String,
    pub task: String,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owns: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub check: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub goal: Goal,
    #[serde(default)]
    pub threads: Vec<Thread>,
    #[serde(default)]
    pub seats: Vec<SeatSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub tools: Option<Vec<String>>,
    #[serde(default)]
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typical: Option<Typical>,
}

impl Profile {
    pub fn has(&self, tool: &str) -> bool {
        self.tools
            .as_ref()
            .is_none_or(|tools| tools.iter().any(|have| have == tool))
    }

    pub fn covers(&self, needs: &[String]) -> bool {
        needs.iter().all(|tool| self.has(tool))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub profile: String,
    #[serde(default)]
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub picks: BTreeMap<String, Pick>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanFault {
    NoTitle,
    BadName,
    ReservedName,
    DuplicateThread,
    DuplicateSeat,
    UnknownThread,
    Strands,
    BadPath,
    UnknownAfter,
    Loops,
    Collides,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NotOpen,
    Closed,
    Actor,
    Plan(PlanFault),
    Nothing,
    UnknownSeat,
    UnknownProfile,
    DuplicateProfile,
    MissingTool,
    Started,
    NotCast,
    WrongProfile,
    NotLive,
    Ended,
    Waits,
    Spent,
    Unchecked,
    BadKey,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotOpen => "no swarm is open on this tape: a plan by the coordinator opens one",
            Self::Closed => "the swarm is closed",
            Self::Actor => "this actor may not write this event",
            Self::Plan(PlanFault::NoTitle) => "the plan has no goal title",
            Self::Plan(PlanFault::BadName) => {
                "a seat name or thread id is not 1 to 32 of A-Z a-z 0-9 _ -"
            }
            Self::Plan(PlanFault::ReservedName) => "a seat is named user or coordinator",
            Self::Plan(PlanFault::DuplicateThread) => "two threads share an id",
            Self::Plan(PlanFault::DuplicateSeat) => "two seats share a name",
            Self::Plan(PlanFault::UnknownThread) => {
                "a seat sits in a thread the plan does not have"
            }
            Self::Plan(PlanFault::Strands) => {
                "the plan drops the thread of a seat that has already started"
            }
            Self::Plan(PlanFault::BadPath) => {
                "an owned path is not a plain relative path: no leading /, no . or .. part"
            }
            Self::Plan(PlanFault::UnknownAfter) => {
                "a seat waits for a seat the plan does not have"
            }
            Self::Plan(PlanFault::Loops) => "seats wait for each other in a circle",
            Self::Plan(PlanFault::Collides) => {
                "two seats own the same path and neither waits for the other: give one `after` the other, or split the paths"
            }
            Self::Nothing => "the event names nothing to change",
            Self::UnknownSeat => "no such seat in the plan",
            Self::UnknownProfile => "no such profile in the offer",
            Self::DuplicateProfile => "two profiles in the offer share a name",
            Self::MissingTool => "the profile lacks a tool the seat needs",
            Self::Started => "the seat has already started; its cast is sealed",
            Self::NotCast => "the user has not confirmed a profile for this seat",
            Self::WrongProfile => "the user confirmed a different profile for this seat",
            Self::NotLive => "the seat is not running",
            Self::Ended => "the seat has already ended",
            Self::Waits => "the seat waits for a seat that has not finished",
            Self::Spent => "the swarm has spent its budget; only the user can raise it",
            Self::Unchecked => {
                "the seat has a check, and this result does not carry a passing run of it"
            }
            Self::BadKey => "a decision key is 1 to 32 of A-Z a-z 0-9 _ -",
        })
    }
}

pub fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|part| !part.is_empty())
}

fn plain(path: &str) -> bool {
    !path.starts_with('/')
        && parts(path).next().is_some()
        && parts(path).all(|part| part != "." && part != "..")
}

pub fn overlap(one: &str, other: &str) -> bool {
    let (mut one, mut other) = (parts(one), parts(other));
    loop {
        match (one.next(), other.next()) {
            (Some(left), Some(right)) if left == right => {}
            (Some(_), Some(_)) => return false,
            _ => return true,
        }
    }
}

pub fn named(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_LIMIT
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

impl Plan {
    pub fn check(&self) -> Result<(), Why> {
        let fault = |fault| Err(Why::Plan(fault));
        if self.goal.title.trim().is_empty() {
            return fault(PlanFault::NoTitle);
        }
        for (at, thread) in self.threads.iter().enumerate() {
            if !named(&thread.id) {
                return fault(PlanFault::BadName);
            }
            if self.threads[..at].iter().any(|seen| seen.id == thread.id) {
                return fault(PlanFault::DuplicateThread);
            }
        }
        for (at, seat) in self.seats.iter().enumerate() {
            if !named(&seat.name) {
                return fault(PlanFault::BadName);
            }
            if seat.name == USER || seat.name == COORDINATOR {
                return fault(PlanFault::ReservedName);
            }
            if self.seats[..at].iter().any(|seen| seen.name == seat.name) {
                return fault(PlanFault::DuplicateSeat);
            }
            if !self.threads.iter().any(|thread| thread.id == seat.thread) {
                return fault(PlanFault::UnknownThread);
            }
            if !seat.owns.iter().all(|path| plain(path)) {
                return fault(PlanFault::BadPath);
            }
        }
        Ok(())
    }
}
