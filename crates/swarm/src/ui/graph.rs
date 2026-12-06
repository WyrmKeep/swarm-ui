use std::collections::HashMap;
use std::fmt::Write;

use swarm_tape::{SeatView, Stage, Swarm};

pub const CSS: &str = include_str!("graph.css");
pub const SHEET: &str = "graph";
pub const ROLE: &str = "swarm.graph";
pub const MIME: &str = "image/svg+xml";

const NODE_H: f64 = 44.0;
const PAD_X: f64 = 12.0;
const GAP_X: f64 = 20.0;
const GAP_Y: f64 = 40.0;
const CAPTION_H: f64 = 22.0;
const HALO_H: f64 = 13.0;
const HALO_PAD: f64 = 3.0;
const HALO_DROP: f64 = 2.0;
const CAPTION_BASE: f64 = 12.0;
const MARGIN: f64 = 5.0;
const NAME_W: f64 = 7.4;
const WORD_W: f64 = 6.3;
const MIN_W: f64 = 124.0;
const MAX_W: f64 = 252.0;
const NAME_BASE: f64 = 18.0;
const WORD_BASE: f64 = 34.0;
const ROUND: f64 = 8.0;
const RING: f64 = 3.0;
const ARROW_LONG: f64 = 8.0;
const ARROW_WIDE: f64 = 4.5;
const HALF: f64 = 0.5;
const ELLIPSIS: char = '…';

pub struct Look {
    pub tone: &'static str,
    pub word: String,
    pub cost: String,
    pub held: bool,
}

pub struct Drawing {
    pub svg: String,
    pub width: f64,
    pub height: f64,
    pub alt: String,
}

struct Band<'a> {
    seats: Vec<(usize, SeatView<'a>)>,
}

struct Placed<'a> {
    seat: SeatView<'a>,
    thread: usize,
    look: &'a Look,
    x: f64,
    y: f64,
}

fn ranks(swarm: &Swarm) -> Vec<usize> {
    let index: HashMap<&str, usize> = swarm
        .seats()
        .enumerate()
        .map(|(at, seat)| (seat.name(), at))
        .collect();
    let before: Vec<Vec<usize>> = swarm
        .seats()
        .map(|seat| {
            seat.after()
                .iter()
                .filter_map(|name| index.get(name.as_str()).copied())
                .collect()
        })
        .collect();
    let mut rank = vec![0; before.len()];
    for _ in 0..before.len() {
        let mut moved = false;
        for (at, deps) in before.iter().enumerate() {
            let wanted = deps.iter().map(|dep| rank[*dep] + 1).max().unwrap_or(0);
            if wanted > rank[at] {
                rank[at] = wanted;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    rank
}

fn bands(swarm: &Swarm) -> Vec<Band<'_>> {
    let rank = ranks(swarm);
    let linked = swarm.seats().any(|seat| !seat.after().is_empty());
    let threads = swarm.threads();
    let home = |seat: SeatView<'_>| {
        threads
            .iter()
            .position(|thread| thread.id == seat.thread())
            .unwrap_or(threads.len())
    };
    let mut keyed: Vec<(usize, usize, SeatView<'_>)> = swarm
        .seats()
        .enumerate()
        .map(|(at, seat)| {
            let thread = home(seat);
            (if linked { rank[at] } else { thread }, thread, seat)
        })
        .collect();
    keyed.sort_by_key(|(row, thread, _)| (*row, *thread));
    let mut bands: Vec<Band<'_>> = Vec::new();
    let mut last = None;
    for (row, thread, seat) in keyed {
        match bands.last_mut() {
            Some(band) if last == Some(row) => band.seats.push((thread, seat)),
            _ => {
                bands.push(Band {
                    seats: vec![(thread, seat)],
                });
                last = Some(row);
            }
        }
    }
    bands
}

pub fn order(swarm: &Swarm) -> Vec<String> {
    bands(swarm)
        .into_iter()
        .flat_map(|band| band.seats)
        .map(|(_, seat)| seat.name().to_owned())
        .collect()
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for mark in text.chars() {
        match mark {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

fn clip(text: &str, room: f64, each: f64) -> String {
    let fits = (room / each).floor().max(1.0) as usize;
    if text.chars().count() <= fits {
        return text.to_owned();
    }
    let kept: String = text.chars().take(fits.saturating_sub(1)).collect();
    format!("{kept}{ELLIPSIS}")
}

fn node_width(looks: &HashMap<&str, Look>) -> f64 {
    let wide = looks
        .iter()
        .map(|(name, look)| {
            let name = name.chars().count() as f64 * NAME_W;
            let line = (look.word.chars().count() + look.cost.chars().count() + 1) as f64 * WORD_W;
            name.max(line)
        })
        .fold(0.0, f64::max);
    (wide + PAD_X * 2.0).clamp(MIN_W, MAX_W)
}

fn edge(from: (f64, f64), to: (f64, f64), class: &str, out: &mut String) {
    let bend = (to.1 - from.1) * HALF;
    let _ = write!(
        out,
        "<path class=\"edge {class}\" d=\"M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}\"/>",
        from.0,
        from.1,
        from.0,
        from.1 + bend,
        to.0,
        to.1 - bend,
        to.0,
        to.1 - ARROW_LONG,
    );
    let _ = write!(
        out,
        "<path class=\"head {class}\" d=\"M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z\"/>",
        to.0,
        to.1,
        to.0 - ARROW_WIDE,
        to.1 - ARROW_LONG,
        to.0 + ARROW_WIDE,
        to.1 - ARROW_LONG,
    );
}

pub fn draw(
    swarm: &Swarm,
    look: impl Fn(SeatView<'_>) -> Look,
    selected: Option<&str>,
    limit: f64,
    caption: impl Fn(usize) -> String,
) -> Drawing {
    let bands = bands(swarm);
    let looks: HashMap<&str, Look> = bands
        .iter()
        .flat_map(|band| {
            band.seats
                .iter()
                .map(|(_, seat)| (seat.name(), look(*seat)))
        })
        .collect();
    let node_w = node_width(&looks);
    let per_row = (((limit - MARGIN * 2.0 + GAP_X) / (node_w + GAP_X)).floor() as usize).max(1);
    let mut centers: HashMap<&str, f64> = HashMap::new();
    let mut placed: Vec<Placed<'_>> = Vec::new();
    let mut captions = String::new();
    let mut y = MARGIN;
    let mut right = node_w;
    for band in &bands {
        let starts: Vec<bool> = band
            .seats
            .iter()
            .enumerate()
            .map(|(at, (thread, _))| at == 0 || band.seats[at - 1].0 != *thread)
            .collect();
        for (nth, chunk) in band.seats.chunks(per_row).enumerate() {
            let marks = &starts[nth * per_row..nth * per_row + chunk.len()];
            let top = y;
            if marks.iter().any(|mark| *mark) {
                y += CAPTION_H;
            }
            let mut cursor = MARGIN;
            let mut row: Vec<Placed<'_>> = Vec::with_capacity(chunk.len());
            for (thread, seat) in chunk {
                let aims: Vec<f64> = seat
                    .after()
                    .iter()
                    .filter_map(|name| centers.get(name.as_str()).copied())
                    .collect();
                let x = if aims.is_empty() {
                    cursor
                } else {
                    cursor.max(aims.iter().sum::<f64>() / aims.len() as f64 - node_w * HALF)
                };
                cursor = x + node_w + GAP_X;
                row.push(Placed {
                    seat: *seat,
                    thread: *thread,
                    look: &looks[seat.name()],
                    x,
                    y,
                });
            }
            let first = row.first().map_or(MARGIN, |first| first.x);
            let overflow = (cursor - GAP_X - (limit - MARGIN)).max(0.0);
            let shift = overflow.min(first - MARGIN);
            for node in &mut row {
                node.x -= shift;
                centers.insert(node.seat.name(), node.x + node_w * HALF);
                right = right.max(node.x + node_w);
            }
            let lefts: Vec<(usize, f64)> = row
                .iter()
                .zip(marks)
                .filter(|(_, start)| **start)
                .map(|(node, _)| (node.thread, node.x))
                .collect();
            for (at, (thread, x)) in lefts.iter().enumerate() {
                let stop = lefts
                    .get(at + 1)
                    .map_or(limit - MARGIN, |next| next.1 - GAP_X * HALF);
                let text = clip(&caption(*thread), stop - x, WORD_W);
                let _ = write!(
                    captions,
                    "<rect class=\"under\" x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{HALO_H}\"/>\
                     <text class=\"cap\" x=\"{x:.1}\" y=\"{:.1}\">{}</text>",
                    x - HALO_PAD,
                    top + CAPTION_BASE - HALO_H + HALO_DROP,
                    text.chars().count() as f64 * WORD_W + HALO_PAD * 2.0,
                    top + CAPTION_BASE,
                    escape(&text)
                );
            }
            placed.extend(row);
            y += NODE_H + GAP_Y;
        }
    }
    let width = right + MARGIN;
    let height = (y - GAP_Y + MARGIN).max(MARGIN * 2.0);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width:.0} {height:.0}\" width=\"{width:.0}\" height=\"{height:.0}\">"
    );
    let at: HashMap<&str, &Placed<'_>> =
        placed.iter().map(|node| (node.seat.name(), node)).collect();
    for node in &placed {
        for name in node.seat.after() {
            let Some(from) = at.get(name.as_str()) else {
                continue;
            };
            let class = match from.seat.stage() {
                Stage::Done => "ok",
                Stage::Failed | Stage::Cancelled => "lost",
                _ => "open",
            };
            let hot = selected == Some(from.seat.name()) || selected == Some(node.seat.name());
            let class = if hot {
                format!("{class} hot")
            } else {
                class.to_owned()
            };
            edge(
                (from.x + node_w * HALF, from.y + NODE_H),
                (node.x + node_w * HALF, node.y),
                &class,
                &mut svg,
            );
        }
    }
    svg.push_str(&captions);
    for node in &placed {
        let chosen = selected == Some(node.seat.name());
        let held = if node.look.held { " held" } else { "" };
        let _ = write!(
            svg,
            "<g class=\"node tone-{}{held}{}\">",
            node.look.tone,
            if chosen { " sel" } else { "" }
        );
        if chosen {
            let _ = write!(
                svg,
                "<rect class=\"ring\" x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{:.1}\"/>",
                node.x - RING,
                node.y - RING,
                node_w + RING * 2.0,
                NODE_H + RING * 2.0,
                ROUND + RING
            );
        }
        let _ = write!(
            svg,
            "<rect class=\"under\" x=\"{:.1}\" y=\"{:.1}\" width=\"{node_w:.1}\" height=\"{NODE_H}\" rx=\"{ROUND}\"/>\
             <rect class=\"box\" x=\"{:.1}\" y=\"{:.1}\" width=\"{node_w:.1}\" height=\"{NODE_H}\" rx=\"{ROUND}\"/>",
            node.x, node.y, node.x, node.y
        );
        let inner = node_w - PAD_X * 2.0;
        let _ = write!(
            svg,
            "<text class=\"nm\" x=\"{:.1}\" y=\"{:.1}\">{}</text>",
            node.x + PAD_X,
            node.y + NAME_BASE,
            escape(&clip(node.seat.name(), inner, NAME_W))
        );
        let cost_room = node.look.cost.chars().count() as f64 * WORD_W;
        let word_room = if node.look.cost.is_empty() {
            inner
        } else {
            inner - cost_room - WORD_W
        };
        let _ = write!(
            svg,
            "<text class=\"st\" x=\"{:.1}\" y=\"{:.1}\">{}</text>",
            node.x + PAD_X,
            node.y + WORD_BASE,
            escape(&clip(&node.look.word, word_room, WORD_W))
        );
        if !node.look.cost.is_empty() {
            let _ = write!(
                svg,
                "<text class=\"co\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
                node.x + node_w - PAD_X,
                node.y + WORD_BASE,
                escape(&node.look.cost)
            );
        }
        svg.push_str("</g>");
    }
    svg.push_str("</svg>");
    let rows = bands.len();
    let alt = format!(
        "Dependency graph of {} {} in {} {}",
        placed.len(),
        if placed.len() == 1 { "seat" } else { "seats" },
        rows,
        if rows == 1 { "group" } else { "groups" }
    );
    Drawing {
        svg,
        width,
        height,
        alt,
    }
}
