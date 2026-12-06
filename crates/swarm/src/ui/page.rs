use std::collections::HashMap;

use swarm_tape::{
    Ended, Event, Line, Ms, Phase, Profile, SeatView, Stage, Swarm, ThreadRoll, ThreadState,
    Typical, Usage,
};
use tern_sdk::ui::{
    self, AgentStats, AgentStatus, AgentTool, BadgeSpec, Bound, Column, Extent, Mark, MeterCell,
    Node, Noun, SelectOption, SparkCell, SplitDir, StatItem, Stick, TableRow, Text, TextAlign,
    TextCell, Tone, View,
};
use tern_sdk::{nodes, spans};

use super::app::{App, Ask, BLOCK, Beat, Drawn, Lens, Msg, SPEEDS, budget_micros};
use super::graph;
use super::robot::{self, Pose};
use crate::text;

#[derive(Default)]
pub struct Blobs {
    pub poses: HashMap<Pose, (String, String)>,
    pub graph: Option<Picture>,
}

pub struct Picture {
    pub id: String,
    pub width: f64,
    pub height: f64,
    pub alt: String,
}

const DETAIL_MIN: Bound = Bound::w(Extent::Ch(44.0));
const DETAIL_MAX: Bound = Bound::w(Extent::Ch(60.0));
const READING: Bound = Bound::w(Extent::Ch(66.0));
const PREVIEW: usize = 280;
const SEEK: &str = "seek";
const FEED: &str = "feed";
const PAGE: &str = "page";
const MEMBERS: &str = "members";
const SCREEN: Bound = Bound::h(Extent::Fraction(1.0));
const SCREEN_KEY: &str = "screen";
const CACHE_LIMIT: usize = 4096;
const SIDE_BY_SIDE: u32 = 120;
const DETAIL_COLS: f64 = 64.0;
const FRAME_COLS: f64 = 10.0;
const MIN_ROOM: f64 = 240.0;
const MICROS_PER_DOLLAR: f64 = 1_000_000.0;
const SHOWN_NAMES: usize = 2;
const NO_ESTIMATE: &str = "no estimate";
const OTHER_SEATS: &str = "Other seats";
const MILLIS: Ms = 1000;
const MINUTE: Ms = 60 * MILLIS;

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

fn tinted(text: impl Into<String>, tone: Tone) -> BadgeSpec {
    let mut badge = BadgeSpec::new(text);
    badge.tone = Some(tone);
    badge
}

fn names(list: &[&str]) -> String {
    match list.split_at_checked(SHOWN_NAMES) {
        Some((shown, rest)) if !rest.is_empty() => {
            format!("{} +{}", shown.join(", "), rest.len())
        }
        _ => list.join(", "),
    }
}

fn blockers<'a>(swarm: &'a Swarm, seat: SeatView<'a>) -> Vec<&'a str> {
    swarm
        .waits(seat)
        .filter(|name| swarm.seat(name).is_none_or(|dep| dep.stage().ended()))
        .collect()
}

fn starved(swarm: &Swarm) -> Vec<&str> {
    if !swarm.broke() {
        return Vec::new();
    }
    swarm
        .seats()
        .filter(|seat| seat.stage() == Stage::Cast)
        .map(SeatView::name)
        .collect()
}

fn headline(app: &App, phase: Phase) -> String {
    let swarm = app.swarm();
    let waiting = starved(swarm).len();
    if phase == Phase::Stalled && waiting > 0 {
        return format!(
            "Budget reached; {waiting} {} to start",
            if waiting == 1 {
                "seat waits"
            } else {
                "seats wait"
            }
        );
    }
    text::headline(swarm, phase)
}

fn lasted(ms: Ms) -> String {
    if ms < MILLIS {
        format!("{ms}ms")
    } else if ms < MINUTE {
        format!("{:.1}s", ms as f64 / MILLIS as f64)
    } else {
        text::span(ms)
    }
}

fn typical_of<'a>(swarm: &'a Swarm, profile: &str) -> Option<&'a Typical> {
    swarm
        .profiles()
        .iter()
        .find(|known| known.name == profile)?
        .typical
        .as_ref()
}

fn option_detail(profile: &Profile) -> String {
    match &profile.typical {
        Some(typical) => format!("{} · {}", profile.model, text::money(typical.micros)),
        None => profile.model.clone(),
    }
}

struct Estimate {
    micros: u64,
    with: usize,
    without: usize,
}

fn estimate(app: &App) -> Estimate {
    let swarm = app.swarm();
    let mut total = Estimate {
        micros: 0,
        with: 0,
        without: 0,
    };
    for seat in swarm.seats().filter(|seat| seat.stage() == Stage::Planned) {
        let typical = app
            .profile_for(seat.name())
            .and_then(|name| typical_of(swarm, &name).copied());
        match typical {
            Some(typical) => {
                total.micros = total.micros.saturating_add(typical.micros);
                total.with += 1;
            }
            None => total.without += 1,
        }
    }
    total
}

fn estimate_line(estimate: &Estimate) -> Text {
    let seats = |count: usize| if count == 1 { "seat" } else { "seats" };
    if estimate.with == 0 {
        return muted("No cost estimate yet: none of these profiles has run a seat before").into();
    }
    let mut line = spans![
        ui::span(format!("Typical cost {}", text::money(estimate.micros))).style("strong"),
        muted(format!(" for {} {}", estimate.with, seats(estimate.with))),
    ];
    if estimate.without > 0 {
        line.push(muted(format!(
            " · {} {} no estimate",
            estimate.without,
            if estimate.without == 1 {
                "seat has"
            } else {
                "seats have"
            }
        )));
    }
    line.into()
}

fn typical_text(typical: Option<&Typical>) -> Text {
    match typical {
        Some(typical) => {
            let mut parts = vec![ui::span(text::money(typical.micros)).style("mono")];
            if typical.seats > 0 {
                parts.push(muted(format!(
                    "  per seat, from {} past {}",
                    typical.seats,
                    if typical.seats == 1 { "seat" } else { "seats" }
                )));
            }
            Text::from(parts)
        }
        None => Text::from(muted("no estimate for this profile yet")),
    }
}

fn cost_cell(micros: u64) -> ui::Cell {
    if micros == 0 {
        ui::Cell::from(TextCell::new("—").tone(Tone::Muted))
    } else {
        ui::Cell::from(text::money(micros))
    }
}

fn thread_meta(roll: &ThreadRoll<'_>) -> String {
    let progress = format!("{} of {} done", roll.tally.done, roll.tally.seats);
    if roll.micros == 0 {
        progress
    } else {
        format!("{progress} · {}", text::money(roll.micros))
    }
}

fn usage_items(usage: Usage) -> Vec<(&'static str, Text)> {
    let mut items = Vec::new();
    if usage.tokens() > 0 {
        let cached = usage.cache_read.saturating_add(usage.cache_write);
        let mut words = vec![
            format!("{} in", text::tokens(usage.input)),
            format!("{} out", text::tokens(usage.output)),
        ];
        if cached > 0 {
            words.push(format!("{} cached", text::tokens(cached)));
        }
        items.push((
            "Tokens",
            Text::from(vec![
                ui::span(text::tokens(usage.tokens())).style("mono"),
                muted(format!("  {}", words.join(" · "))),
            ]),
        ));
    }
    if usage.micros > 0 {
        items.push(("Cost", mono(text::money(usage.micros))));
    }
    items
}

fn working_tool(app: &App, doing: &str, tool: Option<&str>, heard: Option<Ms>) -> AgentTool {
    let tool = tool.unwrap_or_default();
    let intent = doing.strip_prefix(tool).map_or(doing, str::trim_start);
    AgentTool {
        name: tool.to_owned(),
        intent: Some(intent.to_owned()),
        age: heard
            .filter(|_| app.ticking())
            .and_then(|heard| i64::try_from(app.now().saturating_sub(heard)).ok()),
    }
}

fn dependency_badge(swarm: &Swarm, seat: SeatView<'_>) -> Option<BadgeSpec> {
    if !seat.stage().waits() {
        return None;
    }
    if swarm.held(seat) {
        return Some(tinted(
            format!("held by {}", names(&blockers(swarm, seat))),
            Tone::Warning,
        ));
    }
    let waits: Vec<&str> = swarm.waits(seat).collect();
    (!waits.is_empty()).then(|| tinted(format!("waits for {}", names(&waits)), Tone::Pending))
}

fn check_badge(seat: SeatView<'_>) -> Option<BadgeSpec> {
    let checked = seat.checked()?;
    Some(if checked.passed() {
        tinted(format!("checked · {}", lasted(checked.ms)), Tone::Success)
    } else {
        tinted(format!("check failed (exit {})", checked.exit), Tone::Error)
    })
}

fn after_text(swarm: &Swarm, seat: SeatView<'_>) -> Text {
    let mut parts: Vec<ui::Span> = Vec::new();
    for (at, name) in seat.after().iter().enumerate() {
        if at > 0 {
            parts.push(muted(", "));
        }
        parts.push(ui::span(name.clone()).style("mono"));
        parts.push(match swarm.seat(name) {
            Some(dep) => ui::span(format!(" {}", text::stage_word(dep.stage())))
                .style(stage_style(dep.stage(), false)),
            None => ui::span(" not on the plan").style("error"),
        });
    }
    Text::from(parts)
}

fn check_text(seat: SeatView<'_>) -> Text {
    let mut parts = vec![ui::span(seat.check()).style("mono")];
    parts.push(match seat.checked() {
        Some(done) if done.passed() => {
            ui::span(format!("  passed in {}", lasted(done.ms))).style("success")
        }
        Some(done) => ui::span(format!("  failed, exit {}", done.exit)).style("error"),
        None => muted("  not run yet"),
    });
    Text::from(parts)
}

pub fn view(app: &App, blobs: &Blobs) -> View<Msg> {
    let swarm = app.swarm();
    let phase = app.phase();
    let mut main: Vec<Node<Msg>> = nodes![head(app, phase, blobs)];
    if !matches!(swarm, Swarm::Empty) {
        main.push(stats(app).key("stats").into());
        main.push(tabs(app).into());
        main.extend(broke(app));
    }
    match (swarm, app.lens) {
        (Swarm::Empty, _) => main.push(nothing(app)),
        (_, Lens::Overview) => main.push(overview(app, phase)),
        (_, Lens::Board) => main.extend(board(app)),
        (_, Lens::Members) => main.push(members(app)),
        (_, Lens::Graph) => main.push(graph_view(app, blobs)),
        (_, Lens::Tape) => main.push(tape(app)),
    }
    let mut dock: Vec<Node<Msg>> = Vec::new();
    if let Some(ask) = &app.ask {
        dock.push(confirm_strip(app, ask).into());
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
    let scrolls = matches!(app.lens, Lens::Board | Lens::Members);
    if app.tall && scrolls && !matches!(swarm, Swarm::Empty) {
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
    let (body, light) = blobs.poses.get(&pose).cloned().unwrap_or_default();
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
                muted(format!("  {}", headline(app, phase))),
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
        if !matches!(phase, Phase::Preflight | Phase::Planning) && starved(swarm).is_empty() {
            end.push(
                ui::button("Budget…")
                    .key("budget")
                    .variant("quiet")
                    .keys(["b"])
                    .on_click(Msg::AskBudget)
                    .into(),
            );
        }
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
        spent(app),
        StatItem::new("Posts", swarm.posts().to_string())
            .sub(format!("over {}", text::span(heard.saturating_sub(opened)))),
    ])
}

fn spent(app: &App) -> StatItem {
    let swarm = app.swarm();
    let sub = match (app.budget_now(), app.wanted.is_some()) {
        (0, _) => "no budget".to_owned(),
        (budget, true) => format!("of {} once confirmed", text::money(budget)),
        (budget, false) => format!("of {}", text::money(budget)),
    };
    let item = StatItem::new("Spent", text::money(swarm.spent())).sub(sub);
    if swarm.broke() {
        item.tone(Tone::Warning)
    } else {
        item
    }
}

fn broke(app: &App) -> Option<Node<Msg>> {
    let swarm = app.swarm();
    let waiting = starved(swarm);
    if waiting.is_empty() {
        return None;
    }
    let mut card = ui::card()
        .key("broke")
        .tone(Tone::Warning)
        .icon("gauge")
        .head(format!(
            "Budget reached: {} of {} spent",
            text::money(swarm.spent()),
            text::money(swarm.budget())
        ))
        .meta(format!(
            "{} {} to start: {}",
            waiting.len(),
            if waiting.len() == 1 {
                "seat waits"
            } else {
                "seats wait"
            },
            waiting.join(", ")
        ));
    if app.can_act() {
        card = card.end(
            ui::button("Raise budget…")
                .key("raise")
                .variant("primary")
                .keys(["b"])
                .on_click(Msg::AskBudget),
        );
    }
    Some(card.into())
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
        .tab(Lens::Graph.id(), "Graph")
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
        Phase::Stalled if !starved(swarm).is_empty() => return None,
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
        .col(Column::new("model", "Model").mono(true).priority(5.0))
        .col(
            Column::new("typical", "Typical cost")
                .align(TextAlign::End)
                .mono(true)
                .priority(6.0),
        );
    for seat in swarm.seats().filter(|seat| seat.stage() == Stage::Planned) {
        let chosen = app.profile_for(seat.name());
        let model = chosen
            .as_deref()
            .and_then(|name| swarm.profiles().iter().find(|profile| profile.name == name))
            .map_or("", |profile| profile.model.as_str());
        let typical = chosen
            .as_deref()
            .and_then(|name| typical_of(swarm, name))
            .copied();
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
                .cell("model", model)
                .cell(
                    "typical",
                    match typical {
                        Some(typical) => ui::Cell::from(text::money(typical.micros)),
                        None => ui::Cell::from(TextCell::new(NO_ESTIMATE).tone(Tone::Muted)),
                    },
                ),
        );
    }
    let about = ui::text(muted(if phase == Phase::Preflight {
        "The coordinator recommends a profile for each seat. Change any, then confirm."
    } else {
        "The coordinator has not offered a profile for every seat yet."
    }))
    .key("about");
    let mut top: Vec<Node<Msg>> = nodes![about];
    if phase == Phase::Preflight {
        top.push(ui::text(estimate_line(&estimate(app))).key("cost").into());
    }
    top.push(table.into());
    let detail = app
        .selection(Lens::Overview)
        .and_then(|name| swarm.seat(&name))
        .map(|seat| cast_card(app, seat));
    beside("overview", top, detail)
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
                .detail(option_detail(profile))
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
    let typical = chosen.as_deref().and_then(|name| typical_of(swarm, name));
    let facts = ui::kv()
        .key("facts")
        .item("Task", seat.task())
        .item(
            "Needs",
            if seat.needs().is_empty() {
                Text::from(muted("no particular tool"))
            } else {
                mono(seat.needs().join(" "))
            },
        )
        .item("Typical cost", typical_text(typical));
    let mut card = ui::card()
        .icon("user")
        .head(name)
        .meta(seat.thread().to_owned())
        .child(facts)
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
    let budget = app.budget_now();
    let over = budget > 0 && estimate(app).micros >= budget;
    let limit = match budget {
        0 => "No budget".to_owned(),
        budget if over => format!(
            "Budget {}, which the typical cost reaches",
            text::money(budget)
        ),
        budget => format!("Budget {}", text::money(budget)),
    };
    ui::card()
        .key("cast")
        .tone(if over { Tone::Warning } else { Tone::Pending })
        .head(format!(
            "Start {} {} on {}?",
            waiting.len(),
            if waiting.len() == 1 { "seat" } else { "seats" },
            models.join(", ")
        ))
        .meta(format!("{limit} · Nothing spawns until you confirm"))
        .end(
            ui::row()
                .gap("sm")
                .child(
                    ui::button("Budget…")
                        .key("budget")
                        .variant("quiet")
                        .keys(["b"])
                        .on_click(Msg::AskBudget),
                )
                .child(
                    ui::button("Confirm cast")
                        .key("go")
                        .variant("primary")
                        .keys(["enter"])
                        .on_click(Msg::Confirm),
                ),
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
        .col(
            Column::new("spent", "Spent")
                .align(TextAlign::End)
                .mono(true)
                .priority(6.0),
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
                .cell("spent", cost_cell(roll.micros))
                .cell("now", Text::from(muted(now))),
        );
    }
    let mut list: Vec<Node<Msg>> = Vec::new();
    list.extend(banner(app, phase));
    list.push(table.into());
    list.extend(decisions(app));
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
                .meta(thread_meta(roll))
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
        Event::Confirm { cast, budget } => {
            let seats = cast
                .iter()
                .map(|(seat, profile)| format!("{seat} on {profile}"))
                .collect::<Vec<_>>()
                .join(", ");
            let words = match (seats.is_empty(), budget) {
                (false, None) => format!("confirmed {seats}"),
                (false, Some(0)) => format!("confirmed {seats} with no budget"),
                (false, Some(micros)) => format!(
                    "confirmed {seats} with a budget of {}",
                    text::money(*micros)
                ),
                (true, None) => "confirmed nothing".to_owned(),
                (true, Some(0)) => "lifted the budget".to_owned(),
                (true, Some(micros)) => format!("set the budget to {}", text::money(*micros)),
            };
            (format!("{} {words}", line.by), None)
        }
        Event::Spawn {
            seat,
            profile,
            model,
        } => (format!("{seat} started on {profile} ({model})"), None),
        Event::Done { summary, .. } => (format!("{} is done", line.by), Some(summary.as_str())),
        Event::Fail { error, .. } => (format!("{} failed", line.by), Some(error.as_str())),
        Event::Cancel { seat, reason } => (
            format!("{} cancelled {seat}", line.by),
            Some(reason.as_str()),
        ),
        Event::Close { outcome } => (
            format!("{} closed the swarm", line.by),
            Some(outcome.as_str()),
        ),
        Event::Note { text, .. } => (format!("{}: {text}", line.by), None),
        Event::Decide { key, text } => (format!("{} decided {key}", line.by), Some(text.as_str())),
    }
}

fn decision_mark(key: &str) -> Node<Msg> {
    ui::row()
        .key("decision")
        .gap("sm")
        .align("center")
        .child(ui::badge("Decision").tone(Tone::Accent))
        .child(ui::text(mono(key)).key("key"))
        .into()
}

fn decisions(app: &App) -> Option<Node<Msg>> {
    let decided = app.swarm().decisions();
    if decided.is_empty() {
        return None;
    }
    let mut facts = ui::kv().key("facts");
    for decision in decided {
        facts = facts.item(
            decision.key.as_str(),
            spans![
                ui::span(decision.text.clone()),
                muted(format!("  {} · {}", decision.by, text::clock(decision.at))),
            ],
        );
    }
    Some(
        ui::section()
            .key("decisions")
            .head(spans![
                ui::span("Decisions"),
                muted(format!("  {}", decided.len()))
            ])
            .prop("collapsible", true)
            .child(facts)
            .into(),
    )
}

fn entry(beat: &Beat, line: &Line) -> Node<Msg> {
    let id = beat.row.to_string();
    let (title, body) = what(line);
    let (author, time, lead) = match &line.e {
        Event::Post { .. } => (
            title,
            format!("#{} · {}", beat.post, text::clock(line.t)),
            None,
        ),
        Event::Decide { key, .. } => (
            format!("{} decided", line.by),
            format!("decision · {}", text::clock(line.t)),
            Some(decision_mark(key)),
        ),
        _ => {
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
    };
    let mut message = Node::from(
        ui::message()
            .key(id.clone())
            .prop("variant", "flat")
            .prop("author", author)
            .prop("time", time)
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
    .on_action(SEEK, Msg::Open(Lens::Board, id));
    if let Some(lead) = lead {
        message = message.child(lead);
    }
    message.child(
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
                if !app.everything && !matches!(line.e, Event::Post { .. } | Event::Decide { .. }) {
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
                .prop(
                    "text",
                    "Briefs, questions, results and decisions land here.",
                )
                .into(),
        );
    }
    let bar = ui::row()
        .key("bar")
        .justify("between")
        .align("center")
        .child(
            ui::text(muted(
                "Oldest first. Enter on an entry moves the playhead to it.",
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
                .tab("posts", "Entries")
                .tab("everything", "Everything")
                .on_select(|id| Msg::Filter(id.to_owned())),
        );
    [
        bar.into(),
        ui::scroll()
            .key(FEED)
            .stick(Stick::End)
            .noun(Noun::Forms("entry".into(), "entries".into()))
            .grow(1.0)
            .basis(0.0)
            .children(feed)
            .into(),
    ]
}

pub fn anchor(app: &App) -> Option<String> {
    let page = format!("main.{SCREEN_KEY}.{PAGE}");
    match app.lens {
        Lens::Board => {
            let row: usize = app.selection(Lens::Board)?.parse().ok()?;
            let at = app.beats().iter().position(|beat| beat.row == row)?;
            Some(format!("{page}.{FEED}.block{}.{row}", at / BLOCK))
        }
        Lens::Members => {
            let name = app.selection(Lens::Members)?;
            let group = app.swarm().seat(&name).and_then(|seat| {
                GROUPS
                    .iter()
                    .find(|group| (group.holds)(seat.stage()))
                    .map(|group| group.key)
            });
            Some(match group {
                Some(group) => format!("{page}.{MEMBERS}.{group}.{name}"),
                None => format!("{page}.{MEMBERS}.{name}"),
            })
        }
        Lens::Overview | Lens::Graph | Lens::Tape => None,
    }
}

fn ran(app: &App, began: Ms, ended: Option<Ms>, calls: u64, usage: Usage) -> AgentStats {
    let lasted = ended.unwrap_or_else(|| app.now()).saturating_sub(began);
    let ticking = ended.is_none() && app.ticking();
    AgentStats {
        tools: (calls > 0).then_some(calls),
        age: ticking.then(|| i64::try_from(lasted).ok()).flatten(),
        took: (!ticking).then_some(lasted),
        tokens: (usage.tokens() > 0).then(|| usage.tokens()),
        cost: (usage.micros > 0).then(|| usage.micros as f64 / MICROS_PER_DOLLAR),
        ..AgentStats::default()
    }
}

fn coordinator_row(app: &App, picked: bool, unfolded: bool) -> Node<Msg> {
    let swarm = app.swarm();
    let phase = app.phase();
    let status = match (swarm, phase) {
        (Swarm::Closed(_), Phase::Error) => AgentStatus::Failed,
        (Swarm::Closed(_), _) => AgentStatus::Done,
        (_, Phase::Preflight) => AgentStatus::Parked,
        (_, Phase::Stalled) => AgentStatus::Idle,
        (Swarm::Open(_), _) => AgentStatus::Running,
        (Swarm::Empty, _) => AgentStatus::Pending,
    };
    let running = matches!(status, AgentStatus::Running);
    let closed = matches!(swarm, Swarm::Closed(_));
    let mut row = ui::agent(swarm_tape::COORDINATOR)
        .key(swarm_tape::COORDINATOR)
        .task(headline(app, phase))
        .status(status)
        .collapsible(true)
        .collapsed(!unfolded)
        .on_toggle(|collapsed| Msg::Fold(swarm_tape::COORDINATOR.to_owned(), collapsed));
    if let Some((opened, heard)) = swarm.span() {
        row = row.stats(ran(app, opened, closed.then_some(heard), 0, swarm.lead()));
    }
    if running && let Some((note, tool, heard)) = app.last_note(swarm_tape::COORDINATOR) {
        row = row.tool(working_tool(app, note, tool, Some(heard)));
    }
    if picked {
        row = row.mark(Mark::Pick);
    }
    if unfolded {
        let mut facts = ui::kv().key("facts");
        let items = usage_items(swarm.lead());
        let any = !items.is_empty();
        for (label, value) in items {
            facts = facts.item(label, value);
        }
        if any {
            row = row.child(facts);
        }
        row = row.child(
            app.last_word(swarm_tape::COORDINATOR)
                .and_then(|line| what(line).1)
                .map_or_else(
                    || ui::text(muted("No post yet")).key("last").into(),
                    |body| -> Node<Msg> { ui::md(body.to_owned()).key("last").max(READING).into() },
                ),
        );
    }
    row.into()
}

fn member_row(app: &App, seat: SeatView<'_>, picked: bool, unfolded: bool) -> Node<Msg> {
    let now = app.now();
    let swarm = app.swarm();
    let stage = seat.stage();
    let quiet = seat.quiet(now, app.limit);
    let name = seat.name().to_owned();
    let status = match stage {
        Stage::Planned | Stage::Cast => AgentStatus::Pending,
        Stage::Active if quiet => AgentStatus::Idle,
        Stage::Spawning | Stage::Active => AgentStatus::Running,
        Stage::Done => AgentStatus::Done,
        Stage::Failed => AgentStatus::Failed,
        Stage::Cancelled => AgentStatus::Aborted,
    };
    let mut badges = vec![BadgeSpec::new(app.thread_title(seat.thread()))];
    if let Some(heard) = seat.heard().filter(|_| quiet) {
        let mut badge = BadgeSpec::new(format!("quiet {}", text::span(now.saturating_sub(heard))));
        badge.tone = Some(Tone::Warning);
        badges.push(badge);
    }
    badges.extend(dependency_badge(swarm, seat));
    badges.extend(check_badge(seat));
    let toggled = name.clone();
    let mut row = ui::agent(name.clone())
        .key(name.clone())
        .task(seat.task())
        .status(status)
        .badges(badges)
        .collapsible(true)
        .collapsed(!unfolded)
        .on_toggle(move |collapsed| Msg::Fold(toggled.clone(), collapsed));
    if let Some(model) = seat
        .run()
        .map(|run| run.model.clone())
        .filter(|model| !model.is_empty())
        .or_else(|| app.profile_for(&name))
    {
        row = row.model(model);
    }
    if let Some(run) = seat.run() {
        let ended = seat.ended().map(|(at, _)| at);
        row = row.stats(ran(app, run.at, ended, app.calls(&name), seat.usage()));
    }
    if stage == Stage::Active && !seat.doing().is_empty() {
        row = row.tool(working_tool(
            app,
            seat.doing(),
            app.tool(&name),
            seat.heard(),
        ));
    }
    if picked {
        row = row.mark(Mark::Pick);
    }
    if unfolded {
        row = row.children(member_detail(app, seat));
    }
    row.into()
}

fn member_detail(app: &App, seat: SeatView<'_>) -> Vec<Node<Msg>> {
    let now = app.now();
    let stage = seat.stage();
    let name = seat.name().to_owned();
    let mut facts = ui::kv()
        .key("facts")
        .item("Task", seat.task())
        .item("Thread", app.thread_title(seat.thread()));
    if let Some(profile) = seat
        .profile()
        .map(str::to_owned)
        .or_else(|| app.profile_for(&name))
    {
        facts = facts.item("Profile", profile);
    }
    if let Some(run) = seat.run() {
        facts = facts.item("Model", mono(run.model.clone()));
    }
    let swarm = app.swarm();
    if !seat.after().is_empty() {
        facts = facts.item("After", after_text(swarm, seat));
    }
    if !seat.owns().is_empty() {
        facts = facts.item("Owns", mono(seat.owns().join(" ")));
    }
    if !seat.check().is_empty() {
        facts = facts.item("Check", check_text(seat));
    }
    for (label, value) in usage_items(seat.usage()) {
        facts = facts.item(label, value);
    }
    if seat.said() > 0 {
        facts = facts.item("Posts", mono(seat.said().to_string()));
    }
    if let Some(heard) = seat.heard().filter(|_| !stage.ended()) {
        facts = facts.item(
            "Heard",
            mono(format!("{} ago", text::span(now.saturating_sub(heard)))),
        );
    }
    let said = app.last_word(&name).and_then(|line| what(line).1);
    let mut detail: Vec<Node<Msg>> = nodes![facts];
    match seat.ended() {
        Some((_, Ended::Done { summary, .. })) if said.is_none() => {
            detail.push(ui::md(summary.clone()).key("result").max(READING).into());
        }
        Some((_, Ended::Done { .. })) => {}
        Some((_, Ended::Failed { error, .. })) => {
            detail.push(ui::code(error.clone()).key("result").into());
        }
        Some((_, Ended::Cancelled { reason, .. })) => {
            detail.push(ui::text(muted(reason.clone())).key("result").into());
        }
        None => {}
    }
    if let Some(body) = said {
        detail.push(
            ui::section()
                .key("said")
                .prop("head", "Last post")
                .prop("collapsible", true)
                .child(ui::md(body.to_owned()).key("text").max(READING))
                .into(),
        );
    }
    if let Some(Event::Post { body, .. }) = app.brief(&name).map(|line| &line.e) {
        detail.push(
            ui::section()
                .key("brief")
                .prop("head", "Brief")
                .prop("collapsible", true)
                .prop("collapsed", true)
                .child(ui::md(body.clone()).key("text").max(READING))
                .into(),
        );
    }
    if app.can_act() && !stage.ended() {
        detail.push(
            ui::row()
                .key("acts")
                .child(
                    ui::button("Cancel seat…")
                        .key("cancel")
                        .variant("danger")
                        .size("sm")
                        .keys(["x"])
                        .on_click(Msg::AskCancel(name)),
                )
                .into(),
        );
    }
    detail
}

struct Group {
    key: &'static str,
    label: &'static str,
    holds: fn(Stage) -> bool,
}

const GROUPS: [Group; 3] = [
    Group {
        key: "working",
        label: "Working",
        holds: Stage::live,
    },
    Group {
        key: "waiting",
        label: "Waiting",
        holds: Stage::waits,
    },
    Group {
        key: "ended",
        label: "Finished",
        holds: Stage::ended,
    },
];

fn members(app: &App) -> Node<Msg> {
    let swarm = app.swarm();
    let picked = app.selection(Lens::Members);
    let chosen = |name: &str| picked.as_deref() == Some(name);
    let open = |name: &str| app.unfolded.as_deref() == Some(name);
    let mut list: Vec<Node<Msg>> = nodes![coordinator_row(
        app,
        chosen(swarm_tape::COORDINATOR),
        open(swarm_tape::COORDINATOR),
    )];
    let seats: Vec<SeatView<'_>> = app
        .members()
        .into_iter()
        .filter_map(|name| swarm.seat(name))
        .collect();
    for group in GROUPS {
        let rows: Vec<Node<Msg>> = seats
            .iter()
            .filter(|seat| (group.holds)(seat.stage()))
            .map(|seat| member_row(app, *seat, chosen(seat.name()), open(seat.name())))
            .collect();
        if rows.is_empty() {
            continue;
        }
        list.push(
            ui::section()
                .key(group.key)
                .head(spans![
                    ui::span(group.label),
                    muted(format!("  {}", rows.len()))
                ])
                .prop("collapsible", true)
                .children(rows)
                .into(),
        );
    }
    ui::scroll()
        .key(MEMBERS)
        .gap("sm")
        .grow(1.0)
        .basis(0.0)
        .children(list)
        .into()
}

fn room(app: &App) -> f64 {
    let shared = if app.cols >= SIDE_BY_SIDE {
        DETAIL_COLS
    } else {
        0.0
    };
    ((f64::from(app.cols) - shared - FRAME_COLS) * app.cell_w).max(MIN_ROOM)
}

fn look(swarm: &Swarm, seat: SeatView<'_>, now: Ms, limit: Ms) -> graph::Look {
    let stage = seat.stage();
    let quiet = seat.quiet(now, limit);
    let held = swarm.held(seat);
    let waits: Vec<&str> = swarm.waits(seat).collect();
    let word = if held {
        format!("held by {}", names(&blockers(swarm, seat)))
    } else if stage.waits() && !waits.is_empty() {
        format!("waits for {}", names(&waits))
    } else if stage == Stage::Done && seat.checked().is_some_and(|done| done.passed()) {
        "done · checked".to_owned()
    } else if quiet {
        "quiet".to_owned()
    } else {
        text::stage_word(stage).to_owned()
    };
    let micros = seat.usage().micros;
    graph::Look {
        tone: if held {
            "warning"
        } else {
            stage_style(stage, quiet)
        },
        word,
        cost: if micros > 0 {
            text::money(micros)
        } else {
            String::new()
        },
        held,
    }
}

pub fn drawing(app: &App) -> Option<graph::Drawing> {
    let swarm = app.swarm();
    if swarm.seats().len() == 0 {
        return None;
    }
    let now = app.now();
    let selected = app.selection(Lens::Graph);
    Some(graph::draw(
        swarm,
        |seat| look(swarm, seat, now, app.limit),
        selected.as_deref(),
        room(app),
        |at| {
            swarm
                .threads()
                .get(at)
                .map_or_else(|| OTHER_SEATS.to_owned(), |thread| thread.title.clone())
        },
    ))
}

fn graph_card(app: &App, seat: SeatView<'_>) -> ui::Card<Msg> {
    let quiet = seat.quiet(app.now(), app.limit);
    let name = seat.name().to_owned();
    ui::card()
        .icon("user")
        .head(name.clone())
        .meta(spans![
            ui::span(text::stage_word(seat.stage())).style(stage_style(seat.stage(), quiet)),
            muted(format!("  {}", app.thread_title(seat.thread()))),
        ])
        .children(member_detail(app, seat))
        .child(
            ui::row().key("open").child(
                ui::button("Open in Members")
                    .key("open")
                    .variant("quiet")
                    .size("sm")
                    .keys(["enter"])
                    .on_click(Msg::Open(Lens::Graph, name)),
            ),
        )
}

fn graph_view(app: &App, blobs: &Blobs) -> Node<Msg> {
    let swarm = app.swarm();
    let picture: Node<Msg> = match &blobs.graph {
        Some(picture) => ui::image()
            .key("picture")
            .role(graph::ROLE)
            .blob(picture.id.clone())
            .alt(picture.alt.clone())
            .w(picture.width)
            .h(picture.height)
            .into(),
        None => ui::empty("No seats to draw yet")
            .key("picture")
            .prop("variant", "inline")
            .prop("icon", "flow")
            .prop(
                "text",
                "The graph appears once the coordinator has planned the seats.",
            )
            .into(),
    };
    let about = ui::text(muted(
        "An arrow runs from a seat to the seats that wait for it. Dashed arrows are not done yet.",
    ))
    .key("about");
    let list: Vec<Node<Msg>> = nodes![about, picture];
    let detail = app
        .selection(Lens::Graph)
        .and_then(|name| swarm.seat(&name))
        .map(|seat| graph_card(app, seat));
    if app.cols >= SIDE_BY_SIDE {
        return beside("graph", list, detail);
    }
    let mut parts = list;
    parts.extend(detail.map(|card| Node::from(card.key("detail"))));
    ui::col().key("graph").gap("lg").children(parts).into()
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

fn budget_strip(app: &App, entered: &str) -> ui::Card<Msg> {
    let micros = budget_micros(entered);
    let spent = app.swarm().spent();
    let current = match app.budget_now() {
        0 => "no budget".to_owned(),
        budget => text::money(budget),
    };
    let label = if micros == 0 {
        "Lift budget".to_owned()
    } else {
        format!("Set {}", text::money(micros))
    };
    let then = if micros == 0 {
        "No limit: seats start as soon as they can."
    } else if micros <= spent {
        "That is already spent, so seats still waiting to start stay waiting."
    } else {
        "Seats keep starting until the swarm has spent this much."
    };
    ui::card()
        .key("confirm")
        .tone(Tone::Info)
        .head("Set the budget")
        .meta(format!("{} spent · {current} now", text::money(spent)))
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
                        .variant("primary")
                        .keys(["enter"])
                        .on_click(Msg::Yes),
                ),
        )
        .child(
            ui::input()
                .key("budget")
                .prefix("$")
                .text(entered)
                .cursor(entered.len())
                .stepper(true)
                .placeholder("no budget")
                .on_action("inc", Msg::Step(true))
                .on_action("dec", Msg::Step(false)),
        )
        .child(ui::text(then).key("then"))
}

fn confirm_strip(app: &App, ask: &Ask) -> ui::Card<Msg> {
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
        Ask::Budget(entered) => return budget_strip(app, entered),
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
                Event::Decide { key, .. } => format!("decision {key}"),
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
    let keys = hint_spans(&hints(app, phase));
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

type Hint = (&'static [&'static str], &'static str);

const TAB: Hint = (&["tab"], "lenses");
const MOVE: Hint = (&["j", "k"], "move");
const SEAT: Hint = (&["j", "k"], "seat");
const OPEN: Hint = (&["enter"], "open");
const CANCEL_SEAT: Hint = (&["x"], "cancel seat");
const BUDGET: Hint = (&["b"], "budget");
const PLAY: Hint = (&["space"], "play");
const STEP: Hint = (&["left", "right"], "step");
const LIVE: Hint = (&["end"], "live");
const QUIT: Hint = (&["q"], "quit");
const CONFIRM: Hint = (&["enter"], "confirm");
const KEEP: Hint = (&["esc"], "keep");
const DEMO: Hint = (&["d"], "demo");
const NEXT_PROFILE: Hint = (&["m"], "next profile");
const CONFIRM_CAST: Hint = (&["enter"], "confirm cast");

fn hints(app: &App, phase: Phase) -> Vec<Hint> {
    match &app.ask {
        Some(Ask::Budget(_)) => {
            return vec![
                (&["0-9"], "amount"),
                (&["up", "down"], "step"),
                (&["enter"], "set"),
                KEEP,
            ];
        }
        Some(Ask::Close | Ask::Cancel(_)) => return vec![CONFIRM, KEEP],
        None if matches!(app.swarm(), Swarm::Empty) => return vec![DEMO, QUIT],
        None => {}
    }
    let preflight = phase == Phase::Preflight && app.lens == Lens::Overview;
    let mut hints: Vec<Hint> = Vec::new();
    if preflight {
        hints.extend([SEAT, NEXT_PROFILE]);
    } else {
        hints.push(TAB);
        match app.lens {
            Lens::Members => hints.extend([MOVE, OPEN, CANCEL_SEAT]),
            Lens::Graph => hints.extend([SEAT, OPEN, CANCEL_SEAT]),
            Lens::Overview | Lens::Board | Lens::Tape => hints.push(MOVE),
        }
    }
    if app.can_act() && phase != Phase::Planning {
        hints.push(BUDGET);
    }
    if preflight {
        hints.extend([CONFIRM_CAST, TAB]);
    } else {
        hints.push(PLAY);
        if !matches!(app.lens, Lens::Members | Lens::Graph) {
            hints.push(STEP);
        }
        hints.push(LIVE);
    }
    hints.push(QUIT);
    hints
}

fn hint_spans(hints: &[Hint]) -> Vec<ui::Span> {
    let mut spans: Vec<ui::Span> = Vec::new();
    for (at, (keys, word)) in hints.iter().enumerate() {
        spans.extend(keys.iter().map(|name| ui::span(*name).style("key")));
        let gap = if at + 1 == hints.len() { "" } else { "  " };
        spans.push(muted(format!(" {word}{gap}")));
    }
    spans
}
