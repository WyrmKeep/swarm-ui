use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use swarm_tape::{Actor, Event, Line, Ms, Phase, Reel, Row, Stage, Swarm};
use tern_sdk::Key;
use tern_sdk::ui::Node;

use super::graph;
use crate::store::{self, Follow};
use crate::text;

pub const BEAT: Duration = Duration::from_millis(900);
pub const SPEEDS: [u32; 3] = [1, 2, 4];
pub const WINDOW: usize = 100;
pub const BLOCK: usize = 25;
pub const LANE: usize = 24;
pub const POLL: Duration = Duration::from_secs(1);
pub const LENSES: usize = Lens::ALL.len();

const CENT: u64 = 10_000;
const DOLLAR: u64 = 100 * CENT;
const CENT_DIGITS: usize = 2;
const WHOLE_DIGITS: usize = 5;
const BUDGET_CENTS: [u64; 10] = [50, 100, 200, 500, 1000, 2000, 5000, 10_000, 20_000, 50_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lens {
    Overview,
    Board,
    Members,
    Graph,
    Tape,
}

impl Lens {
    pub const ALL: [Self; 5] = [
        Self::Overview,
        Self::Board,
        Self::Members,
        Self::Graph,
        Self::Tape,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Board => "board",
            Self::Members => "members",
            Self::Graph => "graph",
            Self::Tape => "tape",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lens| lens.id() == id)
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|lens| *lens == self).unwrap_or(0)
    }

    fn turn(self, back: bool) -> Self {
        let count = Self::ALL.len();
        Self::ALL[(self.index() + if back { count - 1 } else { 1 }) % count]
    }
}

pub fn budget_text(micros: u64) -> String {
    if micros == 0 {
        return String::new();
    }
    let (whole, part) = (micros / DOLLAR, micros % DOLLAR);
    if part == 0 {
        return whole.to_string();
    }
    let digits = format!("{part:06}");
    format!("{whole}.{:0<CENT_DIGITS$}", digits.trim_end_matches('0'))
}

pub fn budget_micros(text: &str) -> u64 {
    text::dollars(text).unwrap_or(0)
}

fn type_mark(text: &mut String, mark: char) {
    if mark == '.' && !text.contains('.') {
        if text.is_empty() {
            text.push('0');
        }
        text.push('.');
    } else if mark.is_ascii_digit() {
        let room = match text.split_once('.') {
            Some((_, part)) => part.len() < CENT_DIGITS,
            None => text.len() < WHOLE_DIGITS,
        };
        if !room {
            return;
        }
        if text == "0" {
            text.clear();
        }
        text.push(mark);
    }
}

fn raised(current: u64, spent: u64) -> u64 {
    let floor = current.max(spent);
    BUDGET_CENTS
        .iter()
        .map(|cents| cents * CENT)
        .find(|step| *step > floor)
        .unwrap_or(current)
}

fn lowered(current: u64) -> u64 {
    BUDGET_CENTS
        .iter()
        .rev()
        .map(|cents| cents * CENT)
        .find(|step| *step < current)
        .unwrap_or(current)
}

#[derive(Clone, Debug)]
pub enum Msg {
    Lens(String),
    Pick(Lens, String),
    Open(Lens, String),
    Seek(usize),
    First,
    Back,
    Toggle,
    Forward,
    Live,
    Speed,
    Demo,
    Fold(String, bool),
    Recast(String, String),
    Confirm,
    AskClose,
    AskCancel(String),
    AskBudget,
    Step(bool),
    Yes,
    No,
    Filter(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Close,
    Cancel(String),
    Budget(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Live,
    At(usize),
}

pub enum Source {
    Nothing,
    Tape { path: PathBuf, follow: Follow },
    Demo { over: Option<PathBuf> },
}

#[derive(Default)]
pub struct Drawn {
    pub entries: HashMap<usize, Node<Msg>>,
    pub blocks: HashMap<(usize, bool), Node<Msg>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub row: usize,
    pub post: u32,
}

pub struct App {
    pub reel: Reel,
    pub source: Source,
    pub head: Head,
    past: Swarm,
    pub lens: Lens,
    picked: [Option<String>; LENSES],
    pub play: Option<Instant>,
    pub speed: u32,
    pub ask: Option<Ask>,
    pub draft: BTreeMap<String, String>,
    pub everything: bool,
    pub note: String,
    pub wanted: Option<u64>,
    pub cols: u32,
    pub cell_w: f64,
    pub limit: Ms,
    pub still: bool,
    pub wall: Ms,
    pub roaming: bool,
    pub tall: bool,
    pub unfolded: Option<String>,
    index: Vec<Beat>,
    indexed: usize,
    scanned: usize,
    notes: HashMap<String, Vec<usize>>,
    wrote: HashMap<String, Vec<usize>>,
    said: HashMap<String, Vec<usize>>,
    briefed: HashMap<String, usize>,
    pub drawn: RefCell<Drawn>,
}

impl App {
    pub fn new(source: Source, limit: Ms, still: bool) -> Self {
        Self {
            reel: Reel::default(),
            source,
            head: Head::Live,
            past: Swarm::Empty,
            lens: Lens::Overview,
            picked: Default::default(),
            play: None,
            speed: SPEEDS[0],
            ask: None,
            draft: BTreeMap::new(),
            everything: false,
            note: String::new(),
            wanted: None,
            cols: 0,
            cell_w: 0.0,
            limit,
            still,
            wall: store::now(),
            roaming: false,
            tall: false,
            unfolded: None,
            index: Vec::new(),
            indexed: 0,
            scanned: 0,
            notes: HashMap::new(),
            wrote: HashMap::new(),
            said: HashMap::new(),
            briefed: HashMap::new(),
            drawn: RefCell::default(),
        }
    }

    pub fn load(&mut self) -> bool {
        let read = match &mut self.source {
            Source::Tape { follow, .. } => follow.read(&mut self.reel).unwrap_or(0),
            Source::Nothing | Source::Demo { .. } => 0,
        };
        self.reindex();
        read > 0
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.reel.feed(bytes);
        self.reindex();
    }

    fn reindex(&mut self) {
        let beats = self.reel.beats();
        let mut posts = self.index.last().map_or(0, |beat| beat.post);
        for beat in &beats[self.indexed..] {
            let row = *beat as usize;
            let is_post = self.reel.rows()[row]
                .applied()
                .is_some_and(|line| matches!(line.e, Event::Post { .. }));
            posts += u32::from(is_post);
            self.index.push(Beat { row, post: posts });
        }
        self.indexed = beats.len();
        for (row, line) in self.reel.rows()[self.scanned..]
            .iter()
            .enumerate()
            .filter_map(|(at, row)| Some((self.scanned + at, row.applied()?)))
        {
            self.wrote
                .entry(line.by.as_str().to_owned())
                .or_default()
                .push(row);
            match &line.e {
                Event::Post { to, .. } => {
                    self.said
                        .entry(line.by.as_str().to_owned())
                        .or_default()
                        .push(row);
                    self.briefed.entry(to.as_str().to_owned()).or_insert(row);
                }
                Event::Note { .. } => self
                    .notes
                    .entry(line.by.as_str().to_owned())
                    .or_default()
                    .push(row),
                _ => {}
            }
        }
        self.scanned = self.reel.len();
    }

    pub fn is_entry(&self, row: usize) -> bool {
        self.reel.rows()[row]
            .applied()
            .is_some_and(|line| matches!(line.e, Event::Post { .. } | Event::Decide { .. }))
    }

    pub fn beats(&self) -> &[Beat] {
        &self.index
    }

    pub fn beat(&self) -> usize {
        match self.head {
            Head::Live => self.index.len(),
            Head::At(beat) => beat.min(self.index.len()),
        }
    }

    pub fn rows(&self) -> usize {
        match self.head {
            Head::Live => self.reel.len(),
            Head::At(beat) => self.reel.rows_through(beat),
        }
    }

    pub fn shown(&self) -> &[Row] {
        &self.reel.rows()[..self.rows()]
    }

    pub fn swarm(&self) -> &Swarm {
        match self.head {
            Head::Live => self.reel.live(),
            Head::At(_) => &self.past,
        }
    }

    pub fn live(&self) -> bool {
        self.head == Head::Live
    }

    pub fn now(&self) -> Ms {
        match self.head {
            Head::Live if !matches!(self.source, Source::Demo { .. }) => self.wall,
            _ => self
                .shown()
                .iter()
                .rev()
                .find_map(|row| row.applied().map(|line| line.t))
                .unwrap_or(self.wall),
        }
    }

    pub fn ticking(&self) -> bool {
        self.live() && !matches!(self.source, Source::Demo { .. })
    }

    pub fn calls(&self, seat: &str) -> u64 {
        let shown = self.rows();
        let through = |rows: Option<&Vec<usize>>| {
            rows.map_or(0, |rows| rows.partition_point(|row| *row < shown))
        };
        let signed_off = self
            .swarm()
            .seat(seat)
            .is_some_and(|seat| matches!(seat.stage(), Stage::Done | Stage::Failed));
        through(self.wrote.get(seat))
            .saturating_sub(through(self.said.get(seat)))
            .saturating_sub(usize::from(signed_off)) as u64
    }

    pub fn last_note(&self, actor: &str) -> Option<(&str, Option<&str>, Ms)> {
        let rows = self.notes.get(actor)?;
        let at = rows
            .partition_point(|row| *row < self.rows())
            .checked_sub(1)?;
        let line = self.reel.rows()[rows[at]].applied()?;
        match &line.e {
            Event::Note { text, tool, .. } => Some((text.as_str(), tool.as_deref(), line.t)),
            _ => None,
        }
    }

    pub fn tool(&self, seat: &str) -> Option<&str> {
        self.last_note(seat)?.1
    }

    pub fn thread_title(&self, id: &str) -> String {
        self.swarm()
            .threads()
            .iter()
            .find(|thread| thread.id == id)
            .map_or_else(|| id.to_owned(), |thread| thread.title.clone())
    }

    pub fn phase(&self) -> Phase {
        self.swarm().phase(self.now(), self.limit)
    }

    pub fn live_phase(&self) -> Phase {
        self.reel.live().phase(self.wall, self.limit)
    }

    pub fn current(&self) -> Option<(&Beat, &Line)> {
        let beat = self.index.get(self.beat().checked_sub(1)?)?;
        Some((beat, self.reel.rows()[beat.row].applied()?))
    }

    pub fn picked(&self, lens: Lens) -> Option<&str> {
        self.picked[lens.index()].as_deref()
    }

    fn pick(&mut self, lens: Lens, id: Option<String>) {
        self.picked[lens.index()] = id;
    }

    pub fn choices(&self, lens: Lens) -> Vec<String> {
        let swarm = self.swarm();
        match lens {
            Lens::Overview if self.phase() == Phase::Preflight => swarm
                .seats()
                .filter(|seat| seat.stage() == Stage::Planned)
                .map(|seat| seat.name().to_owned())
                .collect(),
            Lens::Overview => swarm
                .threads()
                .iter()
                .map(|thread| thread.id.clone())
                .collect(),
            Lens::Board => self
                .board()
                .1
                .iter()
                .filter(|beat| self.everything || self.is_entry(beat.row))
                .map(|beat| beat.row.to_string())
                .collect(),
            Lens::Members => std::iter::once(swarm_tape::COORDINATOR.to_owned())
                .chain(self.members().into_iter().map(str::to_owned))
                .collect(),
            Lens::Graph => graph::order(swarm),
            Lens::Tape => swarm.seats().map(|seat| seat.name().to_owned()).collect(),
        }
    }

    pub fn members(&self) -> Vec<&str> {
        let swarm = self.swarm();
        let rank = |stage: Stage| match stage {
            Stage::Active | Stage::Spawning => 0,
            Stage::Planned | Stage::Cast => 1,
            Stage::Done | Stage::Failed | Stage::Cancelled => 2,
        };
        let mut seats: Vec<_> = swarm.seats().collect();
        seats.sort_by_key(|seat| rank(seat.stage()));
        seats.into_iter().map(|seat| seat.name()).collect()
    }

    pub fn board(&self) -> (usize, &[Beat]) {
        let shown = self.beat();
        let first = shown.saturating_sub(WINDOW) / BLOCK * BLOCK;
        (first, &self.index[first..shown])
    }

    pub fn selection(&self, lens: Lens) -> Option<String> {
        let choices = self.choices(lens);
        self.picked(lens)
            .filter(|picked| choices.iter().any(|choice| choice == picked))
            .map(str::to_owned)
            .or_else(|| match lens {
                Lens::Board => choices.last().cloned(),
                Lens::Overview | Lens::Members | Lens::Graph | Lens::Tape => {
                    choices.first().cloned()
                }
            })
    }

    fn step_selection(&mut self, by: isize) {
        let choices = self.choices(self.lens);
        if choices.is_empty() {
            return;
        }
        let at = self
            .selection(self.lens)
            .and_then(|picked| choices.iter().position(|choice| *choice == picked))
            .unwrap_or(0);
        let next = at.saturating_add_signed(by).min(choices.len() - 1);
        self.pick(self.lens, Some(choices[next].clone()));
    }

    pub fn lane(&self, seat: &str) -> Vec<f64> {
        let shown = self.rows();
        let total = self.reel.len().max(1);
        let rows = self.wrote.get(seat).map_or(&[][..], Vec::as_slice);
        let before = |row: usize| rows.partition_point(|at| *at < row.min(shown));
        (0..LANE)
            .map(|bucket| {
                let (from, to) = (bucket * total / LANE, (bucket + 1) * total / LANE);
                (before(to) - before(from)) as f64
            })
            .collect()
    }

    pub fn last_word(&self, actor: &str) -> Option<&Line> {
        let rows = self.said.get(actor)?;
        let at = rows
            .partition_point(|row| *row < self.rows())
            .checked_sub(1)?;
        self.reel.rows()[rows[at]].applied()
    }

    pub fn brief(&self, seat: &str) -> Option<&Line> {
        let row = *self.briefed.get(seat).filter(|row| **row < self.rows())?;
        self.reel.rows()[row].applied()
    }

    pub fn profile_for(&self, seat: &str) -> Option<String> {
        self.draft.get(seat).cloned().or_else(|| {
            self.swarm()
                .seat(seat)
                .and_then(|seat| seat.pick())
                .map(|pick| pick.profile.clone())
        })
    }

    pub fn eligible(&self, seat: &str) -> Vec<&str> {
        let swarm = self.swarm();
        let needs = swarm.seat(seat).map_or(&[][..], |seat| seat.needs());
        swarm
            .profiles()
            .iter()
            .filter(|profile| profile.covers(needs))
            .map(|profile| profile.name.as_str())
            .collect()
    }

    fn seek(&mut self, beat: usize) {
        let beat = beat.min(self.index.len());
        self.head = Head::At(beat);
        self.past = self.reel.at(self.reel.rows_through(beat));
        let row = self.index.get(beat.wrapping_sub(1)).map(|beat| beat.row);
        self.pick(Lens::Board, row.map(|row| row.to_string()));
        if let Some(Actor::Seat(name)) = self.current().map(|(_, line)| line.by.clone()) {
            self.pick(Lens::Tape, Some(name.clone()));
            self.pick(Lens::Graph, Some(name.clone()));
            self.pick(Lens::Members, Some(name));
        }
    }

    fn go_live(&mut self) {
        self.head = Head::Live;
        self.play = None;
        self.past = Swarm::Empty;
        self.pick(Lens::Board, None);
    }

    fn pace(&self) -> Duration {
        BEAT / self.speed
    }

    fn toggle(&mut self) {
        if self.play.take().is_some() {
            return;
        }
        if self.index.is_empty() {
            return;
        }
        if self.beat() >= self.index.len() {
            self.seek(0);
        }
        self.play = Some(Instant::now() + self.pace());
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(due) = self.play else {
            return false;
        };
        if now < due {
            return false;
        }
        let next = self.beat() + 1;
        if next >= self.index.len() && !matches!(self.source, Source::Demo { .. }) {
            self.go_live();
        } else if next > self.index.len() {
            self.play = None;
        } else {
            self.seek(next);
            self.play = Some(now + self.pace());
        }
        true
    }

    pub fn wake_in(&self, now: Instant) -> Option<Duration> {
        let play = self.play.map(|due| due.saturating_duration_since(now));
        let stall = self
            .reel
            .live()
            .next_change(self.wall, self.limit)
            .map(|due| Duration::from_millis(due.saturating_sub(self.wall)));
        let poll = self.roaming.then_some(POLL);
        [play, stall, poll].into_iter().flatten().min()
    }

    fn write(&mut self, by: Actor, e: Event) {
        let line = Line {
            t: store::now(),
            by,
            e,
        };
        let verdict = match &mut self.source {
            Source::Tape { path, follow } => store::claim(path, &line)
                .and_then(|(_, verdict)| follow.read(&mut self.reel).map(|_| Some(verdict))),
            Source::Demo { .. } | Source::Nothing => {
                self.reel.feed(&line.to_bytes());
                Ok(self.reel.rows().last().map(|row| row.verdict))
            }
        };
        self.reindex();
        self.note = match verdict {
            Ok(Some(swarm_tape::Verdict::Rejected(why))) => format!("Not accepted: {why}"),
            Err(error) => format!("Could not write the tape: {error}"),
            Ok(_) => String::new(),
        };
    }

    fn confirm(&mut self) {
        let cast: BTreeMap<String, String> = self
            .swarm()
            .seats()
            .filter(|seat| seat.stage() == Stage::Planned)
            .filter_map(|seat| Some((seat.name().to_owned(), self.profile_for(seat.name())?)))
            .collect();
        if cast.is_empty() {
            return;
        }
        let budget = self.wanted.take();
        self.write(Actor::User, Event::Confirm { cast, budget });
        self.draft.clear();
    }

    fn set_budget(&mut self, micros: u64) {
        if self.phase() == Phase::Preflight {
            self.wanted = Some(micros);
        } else if micros != self.swarm().budget() {
            self.write(
                Actor::User,
                Event::Confirm {
                    cast: BTreeMap::new(),
                    budget: Some(micros),
                },
            );
        }
    }

    pub fn budget_now(&self) -> u64 {
        self.wanted.unwrap_or_else(|| self.swarm().budget())
    }

    fn cycle(&mut self, back: bool) {
        let Some(seat) = self.selection(Lens::Overview) else {
            return;
        };
        let eligible = self.eligible(&seat);
        if eligible.is_empty() {
            return;
        }
        let at = self
            .profile_for(&seat)
            .and_then(|current| eligible.iter().position(|name| *name == current))
            .unwrap_or(0);
        let next = (at + if back { eligible.len() - 1 } else { 1 }) % eligible.len();
        let profile = eligible[next].to_owned();
        self.draft.insert(seat, profile);
    }

    pub fn can_act(&self) -> bool {
        self.live() && matches!(self.swarm(), Swarm::Open(_))
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Lens(id) => self.lens = Lens::from_id(&id).unwrap_or(self.lens),
            Msg::Pick(lens, id) => self.pick(lens, Some(id)),
            Msg::Open(Lens::Board, id) => {
                if let Some(at) = id
                    .parse::<usize>()
                    .ok()
                    .and_then(|row| self.index.iter().position(|beat| beat.row == row))
                {
                    self.play = None;
                    self.seek(at + 1);
                }
            }
            Msg::Open(Lens::Tape | Lens::Overview | Lens::Graph, id) => {
                if self.swarm().seat(&id).is_some() {
                    self.lens = Lens::Members;
                    self.unfolded = Some(id.clone());
                }
                self.pick(Lens::Members, Some(id));
            }
            Msg::Open(Lens::Members, id) => {
                let folds = self.unfolded.as_deref() == Some(id.as_str());
                self.update(Msg::Fold(id, folds));
            }
            Msg::Fold(id, collapsed) => {
                self.unfolded = (!collapsed).then(|| id.clone());
                self.pick(Lens::Members, Some(id));
            }
            Msg::Seek(beat) => {
                self.play = None;
                self.seek(beat);
            }
            Msg::First => {
                self.play = None;
                self.seek(0);
            }
            Msg::Back => {
                self.play = None;
                self.seek(self.beat().saturating_sub(1));
            }
            Msg::Forward => {
                self.play = None;
                self.seek(self.beat() + 1);
            }
            Msg::Toggle => self.toggle(),
            Msg::Live => self.go_live(),
            Msg::Speed => {
                let at = SPEEDS
                    .iter()
                    .position(|speed| *speed == self.speed)
                    .unwrap_or(0);
                self.speed = SPEEDS[(at + 1) % SPEEDS.len()];
            }
            Msg::Demo => self.start_demo(),
            Msg::Recast(seat, profile) => {
                if self.eligible(&seat).contains(&profile.as_str()) {
                    self.draft.insert(seat, profile);
                }
            }
            Msg::Confirm if self.can_act() => self.confirm(),
            Msg::Confirm => {}
            Msg::AskClose if self.can_act() => self.ask = Some(Ask::Close),
            Msg::AskCancel(seat) if self.can_act() => self.ask = Some(Ask::Cancel(seat)),
            Msg::AskBudget if self.can_act() && self.phase() != Phase::Planning => {
                self.ask = Some(Ask::Budget(budget_text(self.budget_now())));
            }
            Msg::AskClose | Msg::AskCancel(_) | Msg::AskBudget => {}
            Msg::Step(up) => {
                let spent = self.swarm().spent();
                if let Some(Ask::Budget(text)) = &mut self.ask {
                    let now = budget_micros(text);
                    *text = budget_text(if up { raised(now, spent) } else { lowered(now) });
                }
            }
            Msg::Yes => match self.ask.take() {
                Some(Ask::Close) => self.write(
                    Actor::User,
                    Event::Close {
                        outcome: "Closed from the panel.".into(),
                    },
                ),
                Some(Ask::Cancel(seat)) => self.write(
                    Actor::User,
                    Event::Cancel {
                        seat,
                        reason: "Cancelled from the panel.".into(),
                    },
                ),
                Some(Ask::Budget(text)) => self.set_budget(budget_micros(&text)),
                None => {}
            },
            Msg::No => self.ask = None,
            Msg::Filter(id) => self.everything = id == "everything",
        }
    }

    pub fn attach(&mut self, source: Source) {
        self.source = source;
        self.reel = Reel::default();
        self.index.clear();
        self.indexed = 0;
        self.scanned = 0;
        self.wrote.clear();
        self.said.clear();
        self.briefed.clear();
        self.notes.clear();
        *self.drawn.borrow_mut() = Drawn::default();
        self.draft.clear();
        self.wanted = None;
        self.picked = Default::default();
        self.unfolded = None;
        self.ask = None;
        self.go_live();
        self.load();
    }

    pub fn seen(&self) -> Option<&std::path::Path> {
        match &self.source {
            Source::Tape { path, .. } => Some(path),
            Source::Demo { over } => over.as_deref(),
            Source::Nothing => None,
        }
    }

    pub fn start_demo(&mut self) {
        let over = self.seen().map(std::path::Path::to_path_buf);
        self.attach(Source::Demo { over });
        let mut bytes = Vec::new();
        for line in super::demo::tape(store::now()) {
            line.write(&mut bytes);
        }
        self.feed(&bytes);
        self.seek(0);
        self.play = Some(Instant::now() + self.pace());
    }

    pub fn key(&mut self, key: &Key) -> bool {
        if self.ask.is_some() {
            self.ask_key(key);
            return true;
        }
        let preflight = self.lens == Lens::Overview && self.phase() == Phase::Preflight;
        if key.is("escape") || key.is("q") || key.is("ctrl+c") {
            return false;
        } else if key.is("tab") || key.is("]") {
            self.lens = self.lens.turn(false);
        } else if key.is("shift+tab") || key.is("[") {
            self.lens = self.lens.turn(true);
        } else if key.is("down") || key.is("j") {
            self.step_selection(1);
        } else if key.is("up") || key.is("k") {
            self.step_selection(-1);
        } else if key.is("space") {
            self.update(Msg::Toggle);
        } else if key.is("left") || key.is("h") {
            self.update(Msg::Back);
        } else if key.is("right") || key.is("l") {
            self.update(Msg::Forward);
        } else if key.is("home") {
            self.update(Msg::First);
        } else if key.is("end") || key.is("shift+l") {
            self.update(Msg::Live);
        } else if key.is("s") {
            self.update(Msg::Speed);
        } else if key.is("b") {
            self.update(Msg::AskBudget);
        } else if key.is("d") && matches!(self.source, Source::Nothing) {
            self.update(Msg::Demo);
        } else if key.is("f") && self.lens == Lens::Board {
            self.everything = !self.everything;
        } else if preflight && key.is("m") {
            self.cycle(false);
        } else if preflight && key.is("shift+m") {
            self.cycle(true);
        } else if preflight && key.is("enter") && self.can_act() {
            self.update(Msg::Confirm);
        } else if key.is("enter") {
            if let Some(id) = self.selection(self.lens) {
                self.update(Msg::Open(self.lens, id));
            }
        } else if key.is("x") && matches!(self.lens, Lens::Members | Lens::Graph) {
            if let Some(seat) = self.selection(self.lens)
                && self
                    .swarm()
                    .seat(&seat)
                    .is_some_and(|seat| !seat.stage().ended())
            {
                self.update(Msg::AskCancel(seat));
            }
        } else if key.is("shift+c") {
            self.update(Msg::AskClose);
        }
        true
    }

    fn ask_key(&mut self, key: &Key) {
        if key.is("enter") {
            self.update(Msg::Yes);
        } else if key.is("escape") {
            self.update(Msg::No);
        } else if key.is("up") {
            self.update(Msg::Step(true));
        } else if key.is("down") {
            self.update(Msg::Step(false));
        } else if let Some(Ask::Budget(text)) = &mut self.ask {
            if key.is("backspace") {
                text.pop();
            } else if let Some(typed) = key.typed() {
                for mark in typed.chars() {
                    type_mark(text, mark);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{budget_micros, budget_text, lowered, raised};

    const CENT: u64 = 10_000;
    const DOLLAR: u64 = 1_000_000;

    #[test]
    fn a_budget_reads_back_as_it_was_typed() {
        for micros in [DOLLAR, 2 * DOLLAR + 50 * CENT, 12 * DOLLAR + 5 * CENT] {
            assert_eq!(budget_micros(&budget_text(micros)), micros);
        }
        assert_eq!(budget_text(0), "");
        assert_eq!(budget_micros(""), 0);
    }

    #[test]
    fn raising_clears_what_is_already_spent_and_lowering_goes_down() {
        let spent = 2 * DOLLAR + CENT;
        assert!(raised(2 * DOLLAR, spent) > spent);
        assert!(lowered(2 * DOLLAR) < 2 * DOLLAR);
        assert_eq!(lowered(0), 0);
    }
}
