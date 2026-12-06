use std::collections::HashMap;

use swarm_tape::{Ended, Event, Line, Phase, SeatView, Stage, Swarm, ThreadState};
use tern_sdk::ui::{
    self, BadgeSpec, Bound, Column, Extent, MeterCell, Node, Noun, SelectOption, SparkCell,
    SplitDir, StatItem, Stick, TableRow, Text, TextAlign, TextCell, Tone, View,
};
use tern_sdk::{nodes, spans};

use super::app::{App, Ask, BLOCK, Beat, Drawn, Lens, Msg, SPEEDS};
use super::robot::{self, Pose};
use crate::text;

pub type Blobs = HashMap<Pose, (String, String)>;

const DETAIL_MIN: Bound = Bound::w(Extent::Ch(44.0));
const DETAIL_MAX: Bound = Bound::w(Extent::Ch(60.0));
const READING: Bound = Bound::w(Extent::Ch(66.0));
const PREVIEW: usize = 280;
const SEEK: &str = "seek";
const FEED: &str = "feed";
const PAGE: &str = "page";
const SCREEN: Bound = Bound::h(Extent::Fraction(1.0));
const SCREEN_KEY: &str = "screen";
const CACHE_LIMIT: usize = 4096;

fn muted(text: impl Into<String>) -> ui::Span {
    ui::span(text).style("muted")
}

fn mono(text: impl Into<String>) -> Text {
    ui::span(text).style("mono").into()
}

fn stage_tone(stage: Stage, quiet: bool) -> Tone {
    match stage {
        Stage::Planned => Tone::Pending,
        Stage::Cast => Tone::Muted,
        Stage::Spawning => Tone::Info,
        Stage::Active if quiet => Tone::Warning,
        Stage::Active => Tone::Accent,
        Stage::Done => Tone::Success,
        Stage::Failed => Tone::Error,
        Stage::Cancelled => Tone::Muted,
    }
}

fn stage_style(stage: Stage, quiet: bool) -> &'static str {
    match stage {
        Stage::Planned => "pending",
        Stage::Spawning => "info",
        Stage::Active if quiet => "warning",
        Stage::Active => "accent",
        Stage::Done => "success",
        Stage::Failed => "error",
        Stage::Cast | Stage::Cancelled => "muted",
    }
}

fn phase_tone(phase: Phase) -> Tone {
    Pose::of(phase).1
}

fn first_line(body: &str) -> String {
    let line: String = body
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .chars()
        .filter(|mark| !matches!(mark, '*' | '`'))
        .collect();
    match line.char_indices().nth(PREVIEW) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line,
    }
}

fn avatar(name: &str, status: Option<Tone>) -> Node<Msg> {
    let mut avatar = ui::avatar(name)
        .prop("variant", "square")
        .prop("seed", name)
        .prop("size", "sm");
    if let Some(tone) = status {
        avatar = avatar.prop("status", tone);
    }
    avatar.into()
}

pub fn view(app: &App, blobs: &Blobs) -> View<Msg> {
    let swarm = app.swarm();
    let phase = app.phase();
    let mut main: Vec<Node<Msg>> = nodes![head(app, phase, blobs)];
    if !matches!(swarm, Swarm::Empty) {
        main.push(stats(app).key("stats").into());
        main.push(tabs(app).into());
    }
    match (swarm, app.lens) {
        (Swarm::Empty, _) => main.push(nothing(app)),
        (_, Lens::Overview) => main.push(overview(app, phase)),
        (_, Lens::Board) => main.extend(board(app)),
        (_, Lens::Members) => main.push(members(app)),
        (_, Lens::Tape) => main.push(tape(app)),
    }
    let mut dock: Vec<Node<Msg>> = Vec::new();
    if let Some(ask) = &app.ask {
        dock.push(confirm_strip(ask).into());
    } else if phase == Phase::Preflight && app.can_act() {
        dock.push(cast_strip(app).into());
    } else if !app.live() && app.live_phase() == Phase::Preflight {
        dock.push(waiting_strip(app).into());
    }
    if !matches!(swarm, Swarm::Empty) {
        dock.push(transport(app).into());
    }
    dock.push(legend(app, phase).into());
    let mut page = ui::col().key(PAGE).gap("lg").children(main);
    if app.tall && app.lens == Lens::Board && !matches!(swarm, Swarm::Empty) {
        page = page.min(SCREEN).max(SCREEN);
    }
    View::new()
        .main(nodes![
            ui::split()
                .key(SCREEN_KEY)
                .role(robot::SCREEN)
                .dir(SplitDir::Col)
                .grow(1.0)
                .child(page)
        ])
        .dock(dock)
}

fn robot_node(app: &App, phase: Phase, blobs: &Blobs) -> Node<Msg> {
    let (pose, tone) = Pose::of(phase);
    let (body, light) = blobs.get(&pose).cloned().unwrap_or_default();
    let (width, height) = robot::side(pose.sprite().0).unwrap_or_default();
    let role = if app.still {
        format!("swarm.robot.{}", robot::STILL)
    } else {
        let tick = robot::TICKS[app.rows() % robot::TICKS.len()];
        format!("swarm.robot.{}.{tick}", pose.name())
    };
    let light = ui::image()
        .key("light")
        .role("swarm.light")
        .tone(tone)
        .blob(light)
        .alt("")
        .w(width)
        .h(height);
    Node::from(
        ui::image()
            .key(format!("robot.{}", pose.name()))
            .role(role)
            .blob(body)
            .alt(pose.alt())
            .w(width)
            .h(height),
    )
    .child(light)
}

fn head(app: &App, phase: Phase, blobs: &Blobs) -> Node<Msg> {
    let swarm = app.swarm();
    let (title, line) = swarm.goal().map_or(("Swarm", "One tape, folded."), |goal| {
        (goal.title.as_str(), goal.line.as_str())
    });
    let words = ui::col()
        .key("words")
        .gap("xs")
        .child(
            ui::text(ui::span(title).style("title"))
                .key("title")
                .lines(1_u32),
        )
        .child(ui::text(muted(line)).key("line").lines(1_u32))
        .child(
            ui::text(spans![
                ui::span(text::phase_word(phase)).style(match phase_tone(phase) {
                    Tone::Accent => "accent",
                    Tone::Pending => "pending",
                    Tone::Warning => "warning",
                    Tone::Error => "error",
                    Tone::Success => "success",
                    _ => "muted",
                }),
                muted(format!("  {}", text::headline(swarm, phase))),
            ])
            .key("phase"),
        );
    let mut end: Vec<Node<Msg>> = Vec::new();
    end.extend(
        match (app.live(), swarm) {
            (_, Swarm::Empty) => None,
            (true, Swarm::Closed(_)) => Some(ui::badge("Closed").tone(Tone::Muted)),
            (true, Swarm::Open(_)) => Some(ui::badge("Live").tone(Tone::Success)),
            (false, _) => Some(ui::badge("Replay").tone(Tone::Pending)),
        }
        .map(|badge| badge.key("live").into()),
    );
    if app.can_act() {
        end.push(
            ui::button("Close swarm…")
                .key("close")
                .variant("quiet")
                .keys(["shift", "c"])
                .on_click(Msg::AskClose)
                .into(),
        );
    }
    ui::row()
        .key("head")
        .justify("between")
        .align("center")
        .child(
            ui::row()
                .key("start")
                .gap("lg")
                .align("center")
                .child(robot_node(app, phase, blobs))
                .child(words),
        )
        .child(ui::row().key("end").gap("sm").align("center").children(end))
        .into()
}

fn stats(app: &App) -> ui::Stats<Msg> {
    let swarm = app.swarm();
    let tally = swarm.tally();
    let rolls = swarm.rolls();
    let open = rolls
        .iter()
        .filter(|roll| roll.state != ThreadState::Done)
        .count();
    let (opened, heard) = swarm.span().unwrap_or_default();
    let running: Vec<&str> = swarm
        .seats()
        .filter(|seat| seat.stage().live())
        .map(SeatView::name)
        .collect();
    let mut done = StatItem::new("Seats done", format!("{} of {}", tally.done, tally.seats)).sub(
        format!("{} failed · {} cancelled", tally.failed, tally.cancelled),
    );
    if tally.failed > 0 {
        done = done.tone(Tone::Error);
    } else if tally.seats > 0 && tally.done == tally.seats {
        done = done.tone(Tone::Success);
    }
    let mut working =
        StatItem::new("Working", tally.live().to_string()).sub(if running.is_empty() {
            "nobody".to_owned()
        } else {
            running.join(", ")
        });
    if tally.live() > 0 {
        working = working.tone(Tone::Accent);
    }
    ui::stats([
        done,
        working,
        StatItem::new("Threads open", open.to_string()).sub(format!("of {}", rolls.len())),
        StatItem::new("Posts", swarm.posts().to_string())
            .sub(format!("over {}", text::span(heard.saturating_sub(opened)))),
    ])
}

fn tabs(app: &App) -> ui::Tabs<Msg> {
    let swarm = app.swarm();
    let count = |count: usize| muted(count.to_string());
    ui::tabs()
        .key("nav")
        .active(app.lens.id())
        .tab(Lens::Overview.id(), "Overview")
        .tab(
            Lens::Board.id(),
            spans!["Board ", count(swarm.posts() as usize)],
        )
        .tab(
            Lens::Members.id(),
            spans!["Members ", count(swarm.seats().len() + 1)],
        )
        .tab(Lens::Tape.id(), "Tape")
        .on_select(|id| Msg::Lens(id.to_owned()))
}

fn nothing(app: &App) -> Node<Msg> {
    let _ = app;
    ui::empty("No swarm here yet")
        .key("overview")
        .prop("icon", "reel")
        .prop(
            "text",
            "Ask omp to /swarm a task and this page fills in as it happens. Or watch one that already did.",
        )
        .child(
            ui::button("Play the demo")
                .key("demo")
                .variant("primary")
                .keys(["d"])
                .on_click(Msg::Demo),
        )
        .into()
}

fn selectable(lens: Lens, app: &App, empty: &str) -> ui::Table<Msg> {
    let mut table = ui::table()
        .key("table")
        .selectable(true)
        .empty(empty)
        .on_select(move |id| Msg::Pick(lens, id.to_owned()))
        .on_activate(move |id| Msg::Open(lens, id.to_owned()));
    if let Some(id) = app.selection(lens) {
        table = table.selected(id);
    }
    table
}

fn beside(key: &str, list: Vec<Node<Msg>>, detail: Option<ui::Card<Msg>>) -> Node<Msg> {
    let mut parts: Vec<Node<Msg>> = nodes![
        ui::col()
            .key("list")
            .gap("sm")
            .grow(1.0)
            .basis(0.0)
            .children(list)
    ];
    if let Some(card) = detail {
        parts.push(card.key("detail").min(DETAIL_MIN).max(DETAIL_MAX).into());
    }
    ui::row()
        .key(key.to_owned())
        .align("stretch")
        .gap("lg")
        .children(parts)
        .into()
}

fn banner(app: &App, phase: Phase) -> Option<Node<Msg>> {
    let swarm = app.swarm();
    let now = app.now();
    let card = match phase {
        Phase::Error => {
            let mut card = ui::card()
                .tone(Tone::Error)
                .icon("warn")
                .head(text::headline(swarm, phase))
                .meta("The coordinator decides what to retry");
            for seat in swarm.seats() {
                if let Some((_, Ended::Failed { error, .. })) = seat.ended() {
                    card = card.child(
                        ui::text(spans![
                            ui::span(seat.name()).style("strong"),
                            muted(format!("  {error}")),
                        ])
                        .key(seat.name().to_owned()),
                    );
                }
            }
            card
        }
        Phase::Stalled => {
            let quiet: Vec<String> = swarm
                .seats()
                .filter(|seat| seat.quiet(now, app.limit))
                .map(|seat| {
                    format!(
                        "{} for {}",
                        seat.name(),
                        text::span(now.saturating_sub(seat.heard().unwrap_or(now)))
                    )
                })
                .collect();
            let (_, heard) = swarm.span().unwrap_or((now, now));
            ui::card()
                .tone(Tone::Warning)
                .icon("clock")
                .head(format!(
                    "Quiet for {}",
                    text::span(now.saturating_sub(heard))
                ))
                .meta(if quiet.is_empty() {
                    "No seat is running and the coordinator has not closed the swarm".to_owned()
                } else {
                    quiet.join(" · ")
                })
        }
        Phase::Complete => ui::card()
            .tone(Tone::Success)
            .icon("check")
            .head(text::headline(swarm, phase))
            .meta(swarm.outcome().unwrap_or_default().to_owned()),
        _ => return None,
    };
    Some(card.key("banner").into())
}

fn overview(app: &App, phase: Phase) -> Node<Msg> {
    match phase {
        Phase::Planning if app.swarm().seats().len() == 0 => ui::col()
            .key("overview")
            .gap("md")
            .child(ui::shimmer("The coordinator is splitting the work into seats…").key("wait"))
            .child(
                ui::skeleton()
                    .key("ghost")
                    .prop("shape", "rows")
                    .prop("rows", 4),
            )
            .into(),
        Phase::Planning | Phase::Preflight => cast(app, phase),
        _ => threads(app, phase),
    }
}

fn cast(app: &App, phase: Phase) -> Node<Msg> {
    let swarm = app.swarm();
    let mut table = selectable(Lens::Overview, app, "Every seat has a model")
        .col(Column::new("seat", "Seat").grow(1.0).priority(9.0))
        .col(Column::new("task", "Task").priority(3.0))
        .col(Column::new("needs", "Needs").mono(true).priority(2.0))
        .col(Column::new("profile", "Profile").priority(8.0))
        .col(Column::new("model", "Model").mono(true).priority(5.0));
    for seat in swarm.seats().filter(|seat| seat.stage() == Stage::Planned) {
        let chosen = app.profile_for(seat.name());
        let model = chosen
            .as_deref()
            .and_then(|name| swarm.profiles().iter().find(|profile| profile.name == name))
            .map_or("", |profile| profile.model.as_str());
        let changed = app.draft.contains_key(seat.name());
        table = table.row(
            TableRow::new(seat.name())
                .cell("seat", TextCell::new(seat.name()).dot(Tone::Pending))
                .cell("task", seat.task())
                .cell("needs", seat.needs().join(" "))
                .cell(
                    "profile",
                    match chosen {
                        Some(name) if changed => BadgeSpec::new(name).tone(Tone::Accent).into(),
                        Some(name) => BadgeSpec::new(name).into(),
                        None => {
                            ui::Cell::from(TextCell::new("waiting for an offer").tone(Tone::Muted))
                        }
                    },
                )
                .cell("model", model),
        );
    }
    let about = ui::text(muted(if phase == Phase::Preflight {
        "The coordinator recommends a profile for each seat. Change any, then confirm."
    } else {
        "The coordinator has not offered a profile for every seat yet."
    }))
    .key("about");
    let detail = app
        .selection(Lens::Overview)
        .and_then(|name| swarm.seat(&name))
        .map(|seat| cast_card(app, seat));
    beside("overview", nodes![about, table], detail)
}

fn cast_card(app: &App, seat: SeatView<'_>) -> ui::Card<Msg> {
    let swarm = app.swarm();
    let name = seat.name().to_owned();
    let eligible = app.eligible(&name);
    let chosen = app.profile_for(&name);
    let mut select = ui::select()
        .key("profile")
        .prop("label", "Profile")
        .on_change({
            let name = name.clone();
            move |change| {
                Msg::Recast(
                    name.clone(),
                    change.value.as_str().unwrap_or_default().to_owned(),
                )
            }
        });
    for profile in swarm.profiles() {
        select = select.option(
            SelectOption::new(profile.name.clone(), profile.name.clone())
                .detail(profile.model.clone())
                .disabled(!eligible.contains(&profile.name.as_str())),
        );
    }
    if let Some(value) = &chosen {
        select = select.prop("value", value);
    }
    let about = chosen
        .as_deref()
        .and_then(|name| swarm.profiles().iter().find(|profile| profile.name == name))
        .map_or("", |profile| profile.about.as_str());
    let mut card = ui::card()
        .icon("user")
        .head(name)
        .meta(seat.thread().to_owned())
        .child(ui::kv().key("facts").item("Task", seat.task()).item(
            "Needs",
            if seat.needs().is_empty() {
                Text::from(muted("no particular tool"))
            } else {
                mono(seat.needs().join(" "))
            },
        ))
        .child(select)
        .child(ui::text(about).key("about").max(READING));
    if let Some(pick) = seat.pick() {
        let kept = chosen.as_deref() == Some(pick.profile.as_str());
        card = card.child(
            ui::text(spans![
                muted(if kept {
                    "Recommended because: "
                } else {
                    "The coordinator recommended "
                }),
                muted(if kept {
                    pick.why.clone()
                } else {
                    format!("{}: {}", pick.profile, pick.why)
                }),
            ])
            .key("why")
            .max(READING),
        );
    }
    card
}

fn cast_strip(app: &App) -> ui::Card<Msg> {
    let swarm = app.swarm();
    let waiting: Vec<_> = swarm
        .seats()
        .filter(|seat| seat.stage() == Stage::Planned)
        .collect();
    let mut models: Vec<String> = waiting
        .iter()
        .filter_map(|seat| app.profile_for(seat.name()))
        .collect();
    models.sort();
    models.dedup();
    ui::card()
        .key("cast")
        .tone(Tone::Pending)
        .head(format!(
            "Start {} {} on {}?",
            waiting.len(),
            if waiting.len() == 1 { "seat" } else { "seats" },
            models.join(", ")
        ))
        .meta("Nothing spawns until you confirm")
        .end(
            ui::button("Confirm cast")
                .key("go")
                .variant("primary")
                .keys(["enter"])
                .on_click(Msg::Confirm),
        )
}

fn waiting_strip(app: &App) -> ui::Card<Msg> {
    ui::card()
        .key("cast")
        .tone(Tone::Pending)
        .head(format!(
            "Live: {}",
            text::headline(app.reel.live(), Phase::Preflight)
        ))
        .meta("Nothing spawns until you confirm")
        .end(
            ui::button("Go live")
                .key("go")
                .variant("primary")
                .keys(["end"])
                .on_click(Msg::Live),
        )
}

fn threads(app: &App, phase: Phase) -> Node<Msg> {
    let swarm = app.swarm();
    let rolls = swarm.rolls();
    let mut table = selectable(Lens::Overview, app, "The plan has no threads")
        .col(Column::new("thread", "Thread").grow(1.0).priority(9.0))
        .col(Column::new("state", "State").priority(7.0))
        .col(Column::new("progress", "Progress").priority(3.0))
        .col(
            Column::new("done", "Done")
                .align(TextAlign::End)
                .mono(true)
                .priority(8.0),
        )
        .col(Column::new("now", "Now").priority(2.0));
    for roll in &rolls {
        let (word, tone, style) = match roll.state {
            ThreadState::Waiting => ("waiting", Tone::Pending, "pending"),
            ThreadState::Moving => ("moving", Tone::Accent, "accent"),
            ThreadState::Done => ("done", Tone::Success, "success"),
            ThreadState::Failed => ("failed", Tone::Error, "error"),
        };
        let now = swarm
            .seats()
            .filter(|seat| seat.thread() == roll.thread.id && seat.stage() == Stage::Active)
            .map(|seat| format!("{}: {}", seat.name(), seat.doing()))
            .next()
            .unwrap_or_default();
        let share = if roll.tally.seats == 0 {
            0.0
        } else {
            f64::from(roll.tally.ended()) / f64::from(roll.tally.seats)
        };
        table = table.row(
            TableRow::new(roll.thread.id.clone())
                .cell(
                    "thread",
                    TextCell::new(roll.thread.title.clone()).dot(tone.clone()),
                )
                .cell("state", Text::from(ui::span(word).style(style)))
                .cell(
                    "progress",
                    MeterCell {
                        value: Some(share),
                        ..MeterCell::default()
                    },
                )
                .cell("done", format!("{}/{}", roll.tally.done, roll.tally.seats))
                .cell("now", Text::from(muted(now))),
        );
    }
    let mut list: Vec<Node<Msg>> = Vec::new();
    list.extend(banner(app, phase));
    list.push(table.into());
    let detail = app
        .selection(Lens::Overview)
        .and_then(|id| rolls.iter().find(|roll| roll.thread.id == id))
        .map(|roll| {
            let mut facts = ui::kv().key("seats");
            for seat in swarm.seats().filter(|seat| seat.thread() == roll.thread.id) {
                let quiet = seat.quiet(app.now(), app.limit);
                let about = match seat.stage() {
                    Stage::Active if !seat.doing().is_empty() => seat.doing(),
                    _ => seat.task(),
                };
                facts = facts.item(
                    seat.name(),
                    spans![
                        ui::span(text::stage_word(seat.stage()))
                            .style(stage_style(seat.stage(), quiet)),
                        muted(format!("  {about}")),
                    ],
                );
            }
            ui::card()
                .icon("layers")
                .head(roll.thread.title.clone())
                .meta(format!("{} of {} done", roll.tally.done, roll.tally.seats))
                .child(
                    ui::text(muted(roll.thread.goal.clone()))
                        .key("goal")
                        .max(READING),
                )
                .child(facts)
        });
    beside("overview", list, detail)
}

fn what(line: &Line) -> (String, Option<&str>) {
    match &line.e {
        Event::Post { to, body } => (format!("{} → {to}", line.by), Some(body.as_str())),
        Event::Plan(plan) => (
            format!(
                "{} planned {} seats in {} threads",
                line.by,
                plan.seats.len(),
                plan.threads.len()
            ),
            None,
        ),
        Event::Offer(offer) => (
            format!(
                "{} offered a profile for {} seats",
                line.by,
                offer.picks.len()
            ),
            None,
        ),
        Event::Confirm { cast } => (
            format!(
                "{} confirmed {}",
                line.by,
                cast.iter()
                    .map(|(seat, profile)| format!("{seat} on {profile}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None,
        ),
        Event::Spawn {
            seat,
            profile,
            model,
        } => (format!("{seat} started on {profile} ({model})"), None),
        Event::Done { summary } => (format!("{} is done", line.by), Some(summary.as_str())),
        Event::Fail { error } => (format!("{} failed", line.by), Some(error.as_str())),
        Event::Cancel { seat, reason } => (
            format!("{} cancelled {seat}", line.by),
            Some(reason.as_str()),
        ),
        Event::Close { outcome } => (
            format!("{} closed the swarm", line.by),
            Some(outcome.as_str()),
        ),
        Event::Note { text } => (format!("{}: {text}", line.by), None),
    }
}

fn entry(beat: &Beat, line: &Line) -> Node<Msg> {
    let id = beat.row.to_string();
    let (title, body) = what(line);
    if !matches!(line.e, Event::Post { .. }) {
        let tail = body
            .filter(|body| !body.is_empty())
            .map_or_else(String::new, |body| format!(": {}", first_line(body)));
        return Node::from(
            ui::rule()
                .key(id.clone())
                .prop("variant", "note")
                .prop("text", format!("{title}{tail}")),
        );
    }
    Node::from(
        ui::message()
            .key(id.clone())
            .prop("variant", "flat")
            .prop("author", title)
            .prop("time", format!("#{} · {}", beat.post, text::clock(line.t)))
            .prop(
                "actions",
                serde_json::json!([{
                    "act": SEEK,
                    "icon": "reel",
                    "title": "Move the playhead here",
                }]),
            )
            .avatar(avatar(line.by.as_str(), None)),
    )
    .on_action(SEEK, Msg::Open(Lens::Board, id))
    .child(
        ui::md(body.unwrap_or_default().to_owned())
            .key("body")
            .max(READING),
    )
}

fn board(app: &App) -> [Node<Msg>; 2] {
    let rows = app.reel.rows();
    let picked: Option<usize> = app.selection(Lens::Board).and_then(|id| id.parse().ok());
    let (first, window) = app.board();
    let mut feed: Vec<Node<Msg>> = Vec::with_capacity(window.len() / BLOCK + 2);
    if first > 0 {
        feed.push(
            ui::text(muted(format!(
                "{first} earlier entries are on the tape; step back to reach them"
            )))
            .key("earlier")
            .into(),
        );
    }
    let mut drawn = app.drawn.borrow_mut();
    if drawn.entries.len() > CACHE_LIMIT {
        *drawn = Drawn::default();
    }
    let Drawn { entries, blocks } = &mut *drawn;
    let mut any = false;
    for (offset, chunk) in window.chunks(BLOCK).enumerate() {
        let block = first / BLOCK + offset;
        let settled = chunk.len() == BLOCK
            && !picked.is_some_and(|row| chunk.iter().any(|beat| beat.row == row));
        let mut build = || {
            let mut lines: Vec<Node<Msg>> = Vec::with_capacity(chunk.len());
            for beat in chunk {
                let Some(line) = rows[beat.row].applied() else {
                    continue;
                };
                if !app.everything && !matches!(line.e, Event::Post { .. }) {
                    continue;
                }
                let node = entries
                    .entry(beat.row)
                    .or_insert_with(|| entry(beat, line))
                    .clone();
                lines.push(if picked == Some(beat.row) {
                    node.prop("mark", "pick")
                } else {
                    node
                });
            }
            Node::from(ui::col().key(format!("block{block}")).children(lines))
        };
        let node = if settled {
            blocks
                .entry((block, app.everything))
                .or_insert_with(&mut build)
                .clone()
        } else {
            build()
        };
        any |= !node.child_nodes().is_empty();
        feed.push(node);
    }
    drop(drawn);
    if !any {
        feed.push(
            ui::empty("Nobody has posted yet")
                .key("quiet")
                .prop("variant", "inline")
                .prop("icon", "message")
                .prop("text", "Briefs, questions and results land here.")
                .into(),
        );
    }
    let bar = ui::row()
        .key("bar")
        .justify("between")
        .align("center")
        .child(
            ui::text(muted(
                "Oldest first. Enter on a post moves the playhead to it.",
            ))
            .key("about"),
        )
        .child(
            ui::tabs()
                .key("filter")
                .variant("segmented")
                .active(if app.everything {
                    "everything"
                } else {
                    "posts"
                })
                .tab("posts", "Posts")
                .tab("everything", "Everything")
                .on_select(|id| Msg::Filter(id.to_owned())),
        );
    [
        bar.into(),
        ui::scroll()
            .key(FEED)
            .stick(Stick::End)
            .noun(Noun::Forms("post".into(), "posts".into()))
            .grow(1.0)
            .basis(0.0)
            .children(feed)
            .into(),
    ]
}

pub fn anchor(app: &App) -> Option<String> {
    let row: usize = app.selection(Lens::Board)?.parse().ok()?;
    let at = app.beats().iter().position(|beat| beat.row == row)?;
    Some(format!(
        "main.{SCREEN_KEY}.{PAGE}.{FEED}.block{}.{row}",
        at / BLOCK
    ))
}

fn members(app: &App) -> Node<Msg> {
    let swarm = app.swarm();
    let now = app.now();
    let mut table = selectable(Lens::Members, app, "Nobody is on the plan yet")
        .col(Column::new("who", "Member").grow(1.0).priority(9.0))
        .col(Column::new("state", "State").priority(8.0))
        .col(Column::new("profile", "Profile").priority(5.0))
        .col(Column::new("model", "Model").mono(true).priority(3.0))
        .col(Column::new("doing", "Doing").priority(4.0))
        .col(
            Column::new("said", "Posts")
                .align(TextAlign::End)
                .mono(true)
                .priority(2.0),
        )
        .col(
            Column::new("heard", "Heard")
                .align(TextAlign::End)
                .mono(true)
                .priority(1.0),
        );
    let led = match swarm {
        Swarm::Open(open) => Some(open.led),
        Swarm::Empty | Swarm::Closed(_) => None,
    };
    table = table.row(
        TableRow::new(swarm_tape::COORDINATOR)
            .cell(
                "who",
                TextCell::new(swarm_tape::COORDINATOR)
                    .icon("broadcast")
                    .dot(if led.is_some() {
                        Tone::Accent
                    } else {
                        Tone::Muted
                    }),
            )
            .cell("state", Text::from(muted("coordinating")))
            .cell("profile", "")
            .cell("model", "")
            .cell(
                "doing",
                Text::from(muted(text::headline(swarm, app.phase()))),
            )
            .cell("said", "")
            .cell(
                "heard",
                led.map_or_else(String::new, |led| {
                    format!("{} ago", text::span(now.saturating_sub(led)))
                }),
            ),
    );
    for name in app.members() {
        let Some(seat) = swarm.seat(name) else {
            continue;
        };
        let quiet = seat.quiet(now, app.limit);
        let stage = seat.stage();
        let doing = match seat.ended() {
            Some((_, Ended::Done { summary, .. })) => first_line(summary),
            Some((_, Ended::Failed { error, .. })) => first_line(error),
            Some((_, Ended::Cancelled { reason, .. })) => first_line(reason),
            None if quiet => format!("quiet · {}", seat.doing()),
            None => seat.doing().to_owned(),
        };
        table = table.row(
            TableRow::new(name)
                .cell("who", TextCell::new(name).dot(stage_tone(stage, quiet)))
                .cell(
                    "state",
                    Text::from(ui::span(text::stage_word(stage)).style(stage_style(stage, quiet))),
                )
                .cell("profile", seat.profile().unwrap_or_default())
                .cell("model", seat.run().map_or("", |run| run.model.as_str()))
                .cell("doing", Text::from(muted(doing)))
                .cell("said", seat.said().to_string())
                .cell(
                    "heard",
                    seat.heard().map_or_else(String::new, |heard| {
                        format!("{} ago", text::span(now.saturating_sub(heard)))
                    }),
                ),
        );
    }
    let detail = app
        .selection(Lens::Members)
        .map(|name| match swarm.seat(&name) {
            Some(seat) => member_card(app, seat),
            None => ui::card()
                .icon("broadcast")
                .head(swarm_tape::COORDINATOR)
                .meta("Plans the work, offers the cast, starts the seats")
                .child(
                    app.last_word(swarm_tape::COORDINATOR)
                        .and_then(|line| what(line).1)
                        .map_or_else(
                            || ui::text(muted("No post yet")).key("last").into(),
                            |body| -> Node<Msg> {
                                ui::md(body.to_owned()).key("last").max(READING).into()
                            },
                        ),
                ),
        });
    beside("members", nodes![table], detail)
}

fn member_card(app: &App, seat: SeatView<'_>) -> ui::Card<Msg> {
    let now = app.now();
    let stage = seat.stage();
    let quiet = seat.quiet(now, app.limit);
    let name = seat.name().to_owned();
    let mut facts = ui::kv()
        .key("facts")
        .item(
            "State",
            ui::span(text::stage_word(stage)).style(stage_style(stage, quiet)),
        )
        .item("Task", seat.task())
        .item("Thread", seat.thread());
    if let Some(profile) = seat.profile() {
        facts = facts.item("Profile", profile);
    }
    if let Some(run) = seat.run() {
        let end = seat.ended().map_or(now, |(at, _)| at);
        facts = facts
            .item("Model", mono(run.model.clone()))
            .item("Ran for", mono(text::span(end.saturating_sub(run.at))));
    }
    let mut card = ui::card()
        .icon("user")
        .head(name.clone())
        .meta(seat.doing().to_owned())
        .child(facts);
    if app.can_act() && !stage.ended() {
        card = card.end(
            ui::button("Cancel seat…")
                .key("cancel")
                .variant("danger")
                .size("sm")
                .keys(["x"])
                .on_click(Msg::AskCancel(name.clone())),
        );
    }
    match seat.ended() {
        Some((_, Ended::Done { summary, .. })) => {
            card = card.child(ui::md(summary.clone()).key("result").max(READING));
        }
        Some((_, Ended::Failed { error, .. })) => {
            card = card.child(ui::code(error.clone()).key("result"));
        }
        Some((_, Ended::Cancelled { reason, .. })) => {
            card = card.child(ui::text(muted(reason.clone())).key("result"));
        }
        None => {}
    }
    if let Some(Event::Post { body, .. }) = app.brief(&name).map(|line| &line.e) {
        card = card.child(
            ui::section()
                .key("brief")
                .prop("head", "Brief")
                .prop("collapsed", stage.ended())
                .child(ui::md(body.clone()).key("text").max(READING)),
        );
    }
    card
}

fn tape(app: &App) -> Node<Msg> {
    let swarm = app.swarm();
    let now = app.now();
    let mut table = selectable(Lens::Tape, app, "No seats on the tape yet")
        .col(Column::new("seat", "Seat").grow(1.0).priority(9.0))
        .col(Column::new("thread", "Thread").priority(3.0))
        .col(Column::new("lane", "Along the tape").priority(8.0))
        .col(
            Column::new("said", "Posts")
                .align(TextAlign::End)
                .mono(true)
                .priority(4.0),
        )
        .col(Column::new("last", "Last word").priority(2.0));
    for seat in swarm.seats() {
        let quiet = seat.quiet(now, app.limit);
        let last = app
            .last_word(seat.name())
            .and_then(|line| what(line).1)
            .map(first_line)
            .unwrap_or_default();
        table = table.row(
            TableRow::new(seat.name())
                .cell(
                    "seat",
                    TextCell::new(seat.name()).dot(stage_tone(seat.stage(), quiet)),
                )
                .cell("thread", seat.thread())
                .cell("lane", SparkCell::new(app.lane(seat.name())))
                .cell("said", seat.said().to_string())
                .cell("last", Text::from(muted(last))),
        );
    }
    let detail = match app.current() {
        Some((beat, line)) => {
            let (title, body) = what(line);
            let mut card = ui::card().icon("reel").head(title).meta(format!(
                "line {} · {}",
                beat.row + 1,
                text::clock(line.t)
            ));
            card = card.child(
                ui::kv()
                    .key("facts")
                    .item("Written by", line.by.as_str())
                    .item("Event", line.e.word())
                    .item(
                        "Beat",
                        mono(format!("{} of {}", app.beat(), app.beats().len())),
                    ),
            );
            if let Some(body) = body.filter(|body| !body.is_empty()) {
                card = card.child(ui::md(body.to_owned()).key("body").max(READING));
            }
            card
        }
        None => ui::card()
            .icon("reel")
            .head("The start of the tape")
            .child(ui::text(muted("Press space to play it")).key("hint")),
    };
    beside("tape", nodes![table], Some(detail))
}

fn confirm_strip(ask: &Ask) -> ui::Card<Msg> {
    let (question, then, label) = match ask {
        Ask::Close => (
            "Close the swarm?".to_owned(),
            "Every seat still running is cancelled. The tape stays and can be replayed.",
            "Close swarm",
        ),
        Ask::Cancel(seat) => (
            format!("Cancel {seat}?"),
            "Its worker is stopped. A seat runs once; the coordinator can plan a new one.",
            "Cancel seat",
        ),
    };
    ui::card()
        .key("confirm")
        .tone(Tone::Error)
        .head(question)
        .end(
            ui::row()
                .gap("sm")
                .child(
                    ui::button("Keep")
                        .key("keep")
                        .variant("quiet")
                        .keys(["esc"])
                        .on_click(Msg::No),
                )
                .child(
                    ui::button(label)
                        .key("go")
                        .variant("danger")
                        .keys(["enter"])
                        .on_click(Msg::Yes),
                ),
        )
        .child(ui::text(then).key("then"))
}

fn transport(app: &App) -> ui::Row<Msg> {
    let beats = app.beats().len();
    let beat = app.beat();
    let playing = app.play.is_some();
    let icon = |key: &str, icon: &str, title: &str, msg: Msg| {
        ui::button("")
            .key(key.to_owned())
            .icon(icon.to_owned())
            .title(title.to_owned())
            .on_click(msg)
    };
    let place = match app.current() {
        Some((found, line)) => format!(
            "{} · {}",
            match &line.e {
                Event::Post { .. } => format!("post #{}", found.post),
                other => other.word().to_owned(),
            },
            text::clock(line.t)
        ),
        None => "the start".to_owned(),
    };
    ui::row()
        .key("transport")
        .gap("md")
        .align("center")
        .child(
            ui::buttons()
                .key("keys")
                .prop("variant", "toolbar")
                .prop("label", "Playback")
                .child(icon("first", "rewind", "To the start (Home)", Msg::First))
                .child(icon("back", "frame-prev", "Back one (←)", Msg::Back))
                .child(icon(
                    "play",
                    if playing { "pause" } else { "play" },
                    if playing {
                        "Pause (Space)"
                    } else {
                        "Play (Space)"
                    },
                    Msg::Toggle,
                ))
                .child(icon(
                    "forward",
                    "frame-next",
                    "Forward one (→)",
                    Msg::Forward,
                )),
        )
        .child(
            ui::slider()
                .key("head")
                .grow(1.0)
                .prop("value", beat)
                .prop("min", 0)
                .prop("max", beats.max(1))
                .prop("step", 1)
                .prop("unit", format!("of {beats}"))
                .prop("aria", "Playhead")
                .on_change(|change| {
                    Msg::Seek(
                        change
                            .value
                            .as_u64()
                            .and_then(|beat| usize::try_from(beat).ok())
                            .unwrap_or(0),
                    )
                }),
        )
        .child(ui::text(muted(place)).key("place"))
        .child(
            ui::button(format!("{}×", app.speed))
                .key("speed")
                .variant("quiet")
                .keys(["s"])
                .title(format!(
                    "Playback speed: {}",
                    SPEEDS.map(|speed| format!("{speed}×")).join(", ")
                ))
                .on_click(Msg::Speed),
        )
        .child(
            ui::button("Live")
                .key("live")
                .variant("quiet")
                .on(app.live())
                .keys(["end"])
                .on_click(Msg::Live),
        )
}

fn legend(app: &App, phase: Phase) -> ui::Row<Msg> {
    let key = |name: &str| ui::span(name).style("key");
    let keys = if app.ask.is_some() {
        spans![
            key("enter"),
            muted(" confirm  "),
            key("esc"),
            muted(" keep")
        ]
    } else if matches!(app.swarm(), Swarm::Empty) {
        spans![key("d"), muted(" demo  "), key("q"), muted(" quit")]
    } else if phase == Phase::Preflight && app.lens == Lens::Overview {
        spans![
            key("j"),
            key("k"),
            muted(" seat  "),
            key("m"),
            muted(" next profile  "),
            key("enter"),
            muted(" confirm cast  "),
            key("tab"),
            muted(" lenses  "),
            key("q"),
            muted(" quit"),
        ]
    } else {
        spans![
            key("tab"),
            muted(" lenses  "),
            key("j"),
            key("k"),
            muted(" move  "),
            key("space"),
            muted(" play  "),
            key("left"),
            key("right"),
            muted(" step  "),
            key("end"),
            muted(" live  "),
            key("q"),
            muted(" quit"),
        ]
    };
    let rejected = app.reel.rejected();
    let note = if !app.note.is_empty() {
        app.note.clone()
    } else if rejected > 0 {
        format!("{rejected} lines not accepted")
    } else {
        format!("{} lines on the tape", app.reel.len())
    };
    ui::row()
        .key("legend")
        .justify("between")
        .align("center")
        .child(ui::text(keys).key("keys"))
        .child(ui::text(muted(note)).key("note"))
}
