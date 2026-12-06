use crate::event::{Line, Why};
use crate::fold::Swarm;

pub const STRIDE: usize = 512;
const HEAD: &[u8] = b"{\"t\":";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Applied,
    Rejected(Why),
    Garbled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub line: Option<Line>,
    pub verdict: Verdict,
}

impl Row {
    pub fn applied(&self) -> Option<&Line> {
        match self.verdict {
            Verdict::Applied => self.line.as_ref(),
            Verdict::Rejected(_) | Verdict::Garbled => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Reel {
    rows: Vec<Row>,
    beats: Vec<u32>,
    marks: Vec<Swarm>,
    live: Swarm,
    partial: Vec<u8>,
    stride: usize,
    rejected: usize,
}

impl Default for Reel {
    fn default() -> Self {
        Self::with_stride(STRIDE)
    }
}

fn salvage(raw: &[u8]) -> Option<Line> {
    Line::parse(raw).or_else(|| {
        raw.windows(HEAD.len())
            .enumerate()
            .skip(1)
            .filter(|(_, window)| *window == HEAD)
            .find_map(|(from, _)| Line::parse(&raw[from..]))
    })
}

impl Reel {
    pub fn with_stride(stride: usize) -> Self {
        Self {
            rows: Vec::new(),
            beats: Vec::new(),
            marks: vec![Swarm::Empty],
            live: Swarm::Empty,
            partial: Vec::new(),
            stride: stride.max(1),
            rejected: 0,
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut reel = Self::default();
        reel.feed(bytes);
        reel
    }

    pub fn feed(&mut self, bytes: &[u8]) -> usize {
        let before = self.rows.len();
        let mut rest = bytes;
        while let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
            let (head, tail) = rest.split_at(end);
            rest = &tail[1..];
            if self.partial.is_empty() {
                self.take(head);
            } else {
                self.partial.extend_from_slice(head);
                let whole = std::mem::take(&mut self.partial);
                self.take(&whole);
            }
        }
        self.partial.extend_from_slice(rest);
        self.rows.len() - before
    }

    fn take(&mut self, raw: &[u8]) {
        if raw.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let row = match salvage(raw) {
            None => Row {
                line: None,
                verdict: Verdict::Garbled,
            },
            Some(line) => {
                let verdict = match self.live.apply(&line) {
                    Ok(()) => Verdict::Applied,
                    Err(why) => Verdict::Rejected(why),
                };
                Row {
                    line: Some(line),
                    verdict,
                }
            }
        };
        self.rejected += usize::from(row.verdict != Verdict::Applied);
        if row.applied().is_some_and(|line| line.e.beats()) {
            self.beats
                .push(u32::try_from(self.rows.len()).unwrap_or(u32::MAX));
        }
        self.rows.push(row);
        if self.rows.len().is_multiple_of(self.stride) {
            self.marks.push(self.live.clone());
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn beats(&self) -> &[u32] {
        &self.beats
    }

    pub fn live(&self) -> &Swarm {
        &self.live
    }

    pub fn pending(&self) -> usize {
        self.partial.len()
    }

    pub fn rejected(&self) -> usize {
        self.rejected
    }

    pub fn at(&self, rows: usize) -> Swarm {
        let rows = rows.min(self.rows.len());
        if rows == self.rows.len() {
            return self.live.clone();
        }
        let mark = rows / self.stride;
        let mut swarm = self.marks[mark].clone();
        for line in self.rows[mark * self.stride..rows]
            .iter()
            .filter_map(Row::applied)
        {
            let _ = swarm.apply(line);
        }
        swarm
    }

    pub fn beat_before(&self, rows: usize) -> usize {
        self.beats
            .partition_point(|beat| (*beat as usize) < rows.min(self.rows.len()))
    }

    pub fn rows_through(&self, beat: usize) -> usize {
        match beat.checked_sub(1) {
            None => 0,
            Some(at) => self
                .beats
                .get(at)
                .map_or(self.rows.len(), |row| *row as usize + 1),
        }
    }
}
