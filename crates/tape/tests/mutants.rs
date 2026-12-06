use std::collections::BTreeMap;

use swarm_tape::chaos::profiles;
use swarm_tape::event::{named, overlap, parts};
use swarm_tape::{
    Actor, Checked, Ended, Event, Goal, Life, Line, Offer, Phase, Pick, Plan, PlanFault, Reel, Run,
    SeatSpec, Stage, Swarm, Thread, ThreadState, Usage, Verdict, Why,
};

fn line(t: u64, by: &str, e: Event) -> Line {
    Line {
        t,
        by: Actor::from(by),
        e,
    }
}

fn spec(name: &str, thread: &str) -> SeatSpec {
    SeatSpec {
        name: name.into(),
        thread: thread.into(),
        task: format!("Work for {name}"),
        needs: Vec::new(),
        after: Vec::new(),
        owns: Vec::new(),
        check: String::new(),
    }
}

fn planned(seats: Vec<SeatSpec>) -> Event {
    Event::Plan(Plan {
        goal: Goal {
            title: "Ship it".into(),
            line: "Audit, fix, verify.".into(),
        },
        threads: ["x", "y", "z"]
            .iter()
            .map(|id| Thread {
                id: (*id).into(),
                title: format!("Thread {id}"),
                goal: String::new(),
            })
            .collect(),
        seats,
    })
}

fn usage(micros: u64) -> Usage {
    Usage {
        micros,
        ..Usage::default()
    }
}

fn note(text: &str, micros: u64) -> Event {
    Event::Note {
        text: text.into(),
        tool: None,
        usage: Some(usage(micros)),
    }
}

fn done(micros: u64, exit: Option<i32>) -> Event {
    Event::Done {
        summary: "ok".into(),
        check: exit.map(|exit| Checked { exit, ms: 30 }),
        usage: Some(usage(micros)),
    }
}

fn fail(micros: u64) -> Event {
    Event::Fail {
        error: "boom".into(),
        usage: Some(usage(micros)),
    }
}

fn post() -> Event {
    Event::Post {
        to: Actor::Coordinator,
        body: "Halfway there".into(),
    }
}

fn offer(picks: &[(&str, &str)]) -> Event {
    Event::Offer(Offer {
        profiles: profiles(),
        picks: picks
            .iter()
            .map(|(seat, profile)| {
                (
                    (*seat).to_owned(),
                    Pick {
                        profile: (*profile).to_owned(),
                        why: "Fits".into(),
                    },
                )
            })
            .collect(),
    })
}

fn confirm(picks: &[(&str, &str)], budget: u64) -> Event {
    Event::Confirm {
        cast: picks
            .iter()
            .map(|(seat, profile)| ((*seat).to_owned(), (*profile).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        budget: Some(budget),
    }
}

fn spawn(seat: &str, profile: &str) -> Event {
    Event::Spawn {
        seat: seat.into(),
        profile: profile.into(),
        model: "lab/model".into(),
    }
}

fn decide(key: &str, text: &str) -> Event {
    Event::Decide {
        key: key.into(),
        text: text.into(),
    }
}

fn rich_seats() -> Vec<SeatSpec> {
    vec![
        SeatSpec {
            needs: vec!["edit".into()],
            after: vec!["bo".into()],
            owns: vec!["src/ada.rs".into()],
            check: "cargo test".into(),
            ..spec("ada", "x")
        },
        SeatSpec {
            owns: vec!["src/bo.rs".into()],
            check: "cargo test".into(),
            ..spec("bo", "x")
        },
        spec("cy", "y"),
        spec("dee", "y"),
        spec("eli", "z"),
        spec("cam", "z"),
        spec("gus", "x"),
    ]
}

fn rich_picks() -> Vec<(&'static str, &'static str)> {
    vec![
        ("ada", "swift"),
        ("bo", "careful"),
        ("cy", "careful"),
        ("eli", "swift"),
        ("cam", "swift"),
        ("gus", "swift"),
    ]
}

fn rich_open() -> Swarm {
    let picks = rich_picks();
    let mut swarm = Swarm::Empty;
    for step in [
        line(10, "coordinator", planned(rich_seats())),
        line(11, "coordinator", offer(&picks)),
        line(12, "user", confirm(&picks, 700)),
        line(13, "coordinator", spawn("bo", "careful")),
        line(14, "bo", note("Parsing", 20)),
        line(15, "bo", post()),
        line(16, "bo", done(30, Some(0))),
        line(17, "coordinator", spawn("ada", "swift")),
        line(18, "ada", note("Editing", 12)),
        line(19, "ada", post()),
        line(20, "coordinator", spawn("eli", "swift")),
        line(21, "eli", fail(7)),
        line(
            22,
            "user",
            Event::Cancel {
                seat: "cam".into(),
                reason: "Not needed".into(),
            },
        ),
        line(23, "coordinator", spawn("gus", "swift")),
        line(
            24,
            "coordinator",
            Event::Note {
                text: "Leading".into(),
                tool: None,
                usage: Some(Usage {
                    input: 100,
                    micros: 40,
                    ..Usage::default()
                }),
            },
        ),
        line(
            25,
            "coordinator",
            decide("token-span", "Tokens carry a span."),
        ),
        line(26, "user", decide("errors", "Errors name the line.")),
    ] {
        swarm.apply(&step).expect("rich setup line");
    }
    swarm
}

fn simple_plan() -> Event {
    planned(vec![spec("ada", "x")])
}

#[test]
fn actor_identity_and_leadership_are_part_of_the_format() {
    for (name, actor, leads) in [
        ("user", Actor::User, true),
        ("coordinator", Actor::Coordinator, true),
        ("ada", Actor::Seat("ada".into()), false),
    ] {
        assert_eq!(Actor::from(name), actor);
        assert_eq!(Actor::from(name.to_owned()), actor);
        assert_eq!(actor.as_str(), name);
        assert_eq!(String::from(actor.clone()), name);
        assert_eq!(actor.leads(), leads);
        assert_eq!(actor.to_string(), name);
    }
    assert_ne!(Actor::from("User"), Actor::User);
}

#[test]
fn life_predicates_follow_the_one_way_lifecycle() {
    let run = || Run {
        profile: "swift".into(),
        model: "lab/model".into(),
        at: 9,
    };
    let done = Ended::Done {
        run: run(),
        summary: "ok".into(),
        check: None,
    };
    let failed = Ended::Failed {
        run: run(),
        error: "boom".into(),
    };
    let cancelled = Ended::Cancelled {
        run: None,
        reason: "stop".into(),
    };
    assert!(done.done());
    assert!(!failed.done());
    assert!(!cancelled.done());
    assert!(done.run().is_some());
    assert!(failed.run().is_some());
    assert!(cancelled.run().is_none());
    let lives = [
        (Life::Planned, false, false, false, false, false),
        (
            Life::Cast {
                profile: "swift".into(),
            },
            false,
            false,
            false,
            false,
            false,
        ),
        (
            Life::Spawning { run: run() },
            true,
            true,
            false,
            false,
            true,
        ),
        (
            Life::Active {
                run: run(),
                seen: 10,
                doing: "work".into(),
            },
            true,
            true,
            false,
            false,
            true,
        ),
        (
            Life::Ended {
                at: 11,
                how: done.clone(),
            },
            true,
            false,
            true,
            true,
            true,
        ),
        (
            Life::Ended {
                at: 11,
                how: failed.clone(),
            },
            true,
            false,
            true,
            false,
            true,
        ),
        (
            Life::Ended {
                at: 11,
                how: cancelled.clone(),
            },
            true,
            false,
            true,
            false,
            false,
        ),
    ];
    for (life, started, live, ended, is_done, has_run) in lives {
        assert_eq!(life.started(), started);
        assert_eq!(life.live(), live);
        assert_eq!(life.ended(), ended);
        assert_eq!(life.done(), is_done);
        assert_eq!(life.run().is_some(), has_run);
    }
}

#[test]
fn usage_checked_profiles_and_names_keep_their_meaning() {
    let usage = Usage {
        input: 3,
        output: 4,
        cache_read: 5,
        cache_write: 6,
        micros: 70,
    };
    assert_eq!(usage.tokens(), 18);
    assert_eq!(Usage::default().tokens(), 0);
    assert!(Checked { exit: 0, ms: 1 }.passed());
    assert!(!Checked { exit: 1, ms: 1 }.passed());
    assert!(!Checked { exit: -1, ms: 1 }.passed());
    let open = &profiles()[0];
    let careful = &profiles()[1];
    let reader = &profiles()[2];
    assert!(open.has("edit"));
    assert!(careful.has("edit"));
    assert!(!reader.has("edit"));
    assert!(reader.has("read"));
    assert!(open.covers(&["edit".into(), "web_search".into()]));
    assert!(careful.covers(&["edit".into()]));
    assert!(!careful.covers(&["edit".into(), "missing".into()]));
    assert!(named("a"));
    assert!(named(&"a".repeat(32)));
    assert!(!named(&"a".repeat(33)));
    assert!(!named(""));
    assert!(!named("a b"));
    assert!(named("A-z_09"));
    assert!(!named("café"));
}

#[test]
fn paths_overlap_only_when_one_is_a_prefix() {
    assert_eq!(
        parts("src//parser.rs").collect::<Vec<_>>(),
        ["src", "parser.rs"]
    );
    assert!(overlap("src", "src"));
    assert!(overlap("src", "src/parser.rs"));
    assert!(overlap("src/parser.rs", "src"));
    assert!(!overlap("src", "srcs"));
    assert!(!overlap("src/parser.rs", "src/lexer.rs"));
    assert!(!overlap("src", "docs/src"));
}

#[test]
fn a_written_line_keeps_its_shape_and_meaning() {
    let original = line(
        7,
        "ada",
        Event::Note {
            text: "Working".into(),
            tool: None,
            usage: Some(Usage {
                input: 2,
                ..Usage::default()
            }),
        },
    );
    let bytes = original.to_bytes();
    assert_eq!(
        String::from_utf8(bytes.clone()).expect("utf8"),
        "{\"t\":7,\"by\":\"ada\",\"e\":{\"note\":{\"text\":\"Working\",\"usage\":{\"input\":2}}}}\n"
    );
    assert_eq!(Line::parse(&bytes), Some(original.clone()));
    assert_eq!(Line::parse(&bytes[..bytes.len() - 1]), Some(original));
    assert_eq!(Line::parse(b"not json"), None);
    let mut twice = Vec::new();
    let zeroed = line(
        8,
        "ada",
        Event::Done {
            summary: String::new(),
            check: Some(Checked { exit: 0, ms: 0 }),
            usage: Some(Usage::default()),
        },
    );
    zeroed.write(&mut twice);
    assert_eq!(
        String::from_utf8(twice).expect("utf8"),
        "{\"t\":8,\"by\":\"ada\",\"e\":{\"done\":{\"summary\":\"\",\"check\":{\"exit\":0},\"usage\":{}}}}\n"
    );
}

#[test]
fn event_words_and_beats_match_the_tape_vocabulary() {
    let events = vec![
        (simple_plan(), "plan", true),
        (offer(&[]), "offer", true),
        (
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: Some(1),
            },
            "confirm",
            true,
        ),
        (spawn("ada", "swift"), "spawn", true),
        (
            Event::Note {
                text: "x".into(),
                tool: None,
                usage: None,
            },
            "note",
            false,
        ),
        (post(), "post", true),
        (decide("key", "text"), "decide", true),
        (done(0, None), "done", true),
        (fail(0), "fail", true),
        (
            Event::Cancel {
                seat: "ada".into(),
                reason: String::new(),
            },
            "cancel",
            true,
        ),
        (
            Event::Close {
                outcome: String::new(),
            },
            "close",
            true,
        ),
    ];
    for (event, word, beats) in events {
        assert_eq!(event.word(), word);
        assert_eq!(event.beats(), beats);
    }
}

#[test]
fn plan_validation_rejects_each_bad_shape() {
    let valid = match simple_plan() {
        Event::Plan(plan) => plan,
        _ => unreachable!(),
    };
    assert_eq!(valid.check(), Ok(()));
    let fault = |change: &dyn Fn(&mut Plan), wanted: PlanFault| {
        let mut plan = valid.clone();
        change(&mut plan);
        assert_eq!(plan.check(), Err(Why::Plan(wanted)));
    };
    fault(&|plan| plan.goal.title.clear(), PlanFault::NoTitle);
    fault(&|plan| plan.threads[0].id.clear(), PlanFault::BadName);
    fault(
        &|plan| plan.threads.push(plan.threads[0].clone()),
        PlanFault::DuplicateThread,
    );
    fault(&|plan| plan.seats[0].name.clear(), PlanFault::BadName);
    fault(
        &|plan| plan.seats[0].name = "user".into(),
        PlanFault::ReservedName,
    );
    fault(
        &|plan| plan.seats[0].name = "coordinator".into(),
        PlanFault::ReservedName,
    );
    fault(
        &|plan| plan.seats.push(plan.seats[0].clone()),
        PlanFault::DuplicateSeat,
    );
    fault(
        &|plan| plan.seats[0].thread = "missing".into(),
        PlanFault::UnknownThread,
    );
    for path in ["/src", "../src", "src/../x", "src/./x", "//"] {
        fault(
            &|plan| plan.seats[0].owns = vec![path.into()],
            PlanFault::BadPath,
        );
    }
}

#[test]
fn reel_counts_rows_pending_and_rejections_as_it_is_fed() {
    let first = line(1, "coordinator", simple_plan()).to_bytes();
    let rejected = line(
        2,
        "ghost",
        Event::Note {
            text: "too early".into(),
            tool: None,
            usage: None,
        },
    )
    .to_bytes();
    let mut reel = Reel::with_stride(2);
    assert!(reel.is_empty());
    assert_eq!(reel.feed(b" \n\t\n"), 0);
    assert!(reel.is_empty());
    assert_eq!(reel.feed(&first), 1);
    let cut = rejected.len() - 1;
    assert_eq!(reel.feed(&rejected[..cut]), 0);
    assert_eq!(reel.pending(), cut);
    assert_eq!(reel.feed(&rejected[cut..]), 1);
    assert_eq!(reel.feed(b"not json\n"), 1);
    assert_eq!(reel.len(), 3);
    assert!(!reel.is_empty());
    assert_eq!(reel.pending(), 0);
    assert_eq!(reel.rejected(), 2);
    assert_eq!(reel.rows()[0].verdict, Verdict::Applied);
    assert!(reel.rows()[0].applied().is_some());
    assert!(matches!(
        reel.rows()[1].verdict,
        Verdict::Rejected(Why::UnknownSeat)
    ));
    assert_eq!(reel.rows()[1].applied(), None);
    assert_eq!(reel.rows()[2].verdict, Verdict::Garbled);
    assert_eq!(reel.rows()[2].applied(), None);
    let mut split = Reel::with_stride(2);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&first);
    bytes.extend_from_slice(&rejected);
    bytes.extend_from_slice(b"not json\n");
    for byte in &bytes {
        split.feed(&[*byte]);
    }
    assert_eq!(split.rows(), reel.rows());
    assert_eq!(split.live(), reel.live());
}

#[test]
fn reel_salvages_a_line_that_starts_after_a_torn_fragment() {
    let valid = line(1, "coordinator", simple_plan()).to_bytes();
    let mut bytes = b"torn".to_vec();
    bytes.extend_from_slice(&valid);
    let reel = Reel::from_bytes(&bytes);
    assert_eq!(reel.len(), 1);
    assert_eq!(reel.rows()[0].verdict, Verdict::Applied);
    assert!(matches!(reel.live(), Swarm::Open(_)));
}

#[test]
fn reel_replays_marks_and_beats_on_boundaries() {
    let mut reel = Reel::with_stride(2);
    let mut bytes = Vec::new();
    for step in [
        line(1, "coordinator", simple_plan()),
        line(2, "coordinator", offer(&[("ada", "swift")])),
        line(3, "user", confirm(&[("ada", "swift")], 0)),
        line(4, "coordinator", spawn("ada", "swift")),
        line(
            5,
            "ada",
            Event::Note {
                text: "working".into(),
                tool: None,
                usage: None,
            },
        ),
        line(6, "ada", post()),
    ] {
        step.write(&mut bytes);
    }
    reel.feed(&bytes);
    assert_eq!(reel.beats(), [0, 1, 2, 3, 5]);
    for (rows, beats) in [(0, 0), (1, 1), (2, 2), (4, 4), (5, 4), (6, 5), (99, 5)] {
        assert_eq!(reel.beat_before(rows), beats);
    }
    for (beat, rows) in [(0, 0), (1, 1), (2, 2), (4, 4), (5, 6), (6, 6)] {
        assert_eq!(reel.rows_through(beat), rows);
    }
    let mut expected = Swarm::Empty;
    assert_eq!(reel.at(0), expected);
    for (at, row) in reel.rows().iter().enumerate() {
        if let Some(step) = row.applied() {
            expected.apply(step).expect("applied row");
        }
        assert_eq!(reel.at(at + 1), expected);
    }
}

#[test]
fn seat_views_expose_the_facts_of_every_life_stage() {
    let swarm = rich_open();
    let dee = swarm.seat("dee").expect("dee");
    assert_eq!(dee.stage(), Stage::Planned);
    assert_eq!(dee.profile(), None);
    assert_eq!(dee.run(), None);
    assert_eq!(dee.heard(), None);
    assert_eq!(dee.ended(), None);
    assert_eq!(dee.doing(), "");
    assert!(dee.stage().waits());
    assert!(!dee.stage().live());
    assert!(!dee.stage().ended());
    assert!(!dee.quiet(10_000, 1));
    for stage in [
        Stage::Spawning,
        Stage::Active,
        Stage::Done,
        Stage::Failed,
        Stage::Cancelled,
    ] {
        assert!(!stage.waits());
    }

    let cy = swarm.seat("cy").expect("cy");
    assert_eq!(cy.stage(), Stage::Cast);
    assert_eq!(cy.profile(), Some("careful"));
    assert_eq!(cy.pick().map(|pick| pick.profile.as_str()), Some("careful"));
    assert_eq!(cy.run(), None);
    assert_eq!(cy.said(), 0);
    assert_eq!(cy.heard(), None);

    let gus = swarm.seat("gus").expect("gus");
    assert_eq!(gus.stage(), Stage::Spawning);
    assert_eq!(gus.profile(), Some("swift"));
    assert_eq!(gus.run().map(|run| run.at), Some(23));
    assert_eq!(gus.heard(), Some(23));
    assert_eq!(gus.said(), 0);
    assert!(gus.stage().live());

    let ada = swarm.seat("ada").expect("ada");
    assert_eq!(ada.name(), "ada");
    assert_eq!(ada.thread(), "x");
    assert_eq!(ada.task(), "Work for ada");
    assert_eq!(ada.stage(), Stage::Active);
    assert_eq!(ada.needs(), ["edit"]);
    assert_eq!(ada.after(), ["bo"]);
    assert_eq!(ada.owns(), ["src/ada.rs"]);
    assert_eq!(ada.check(), "cargo test");
    assert_eq!(ada.usage().micros, 12);
    assert_eq!(ada.said(), 1);
    assert_eq!(ada.profile(), Some("swift"));
    assert_eq!(ada.run().map(|run| run.at), Some(17));
    assert_eq!(ada.heard(), Some(19));
    assert_eq!(ada.doing(), "Editing");
    assert!(!ada.quiet(29, 10));
    assert!(ada.quiet(30, 10));

    let bo = swarm.seat("bo").expect("bo");
    assert_eq!(bo.stage(), Stage::Done);
    assert_eq!(bo.profile(), Some("careful"));
    assert_eq!(bo.run().map(|run| run.at), Some(13));
    assert_eq!(bo.heard(), Some(16));
    assert_eq!(bo.checked(), Some(Checked { exit: 0, ms: 30 }));
    assert!(matches!(
        bo.ended(),
        Some((16, Ended::Done { check: Some(check), .. })) if check.passed()
    ));
    assert!(bo.stage().ended());

    let eli = swarm.seat("eli").expect("eli");
    assert_eq!(eli.stage(), Stage::Failed);
    assert_eq!(eli.checked(), None);
    assert!(matches!(
        eli.ended(),
        Some((21, Ended::Failed { error, .. })) if error == "boom"
    ));

    let cam = swarm.seat("cam").expect("cam");
    assert_eq!(cam.stage(), Stage::Cancelled);
    assert_eq!(cam.run(), None);
    assert!(matches!(
        cam.ended(),
        Some((22, Ended::Cancelled { reason, .. })) if reason == "Not needed"
    ));
}

#[test]
fn swarm_views_expose_the_ledger_and_waiting_state() {
    let mut swarm = rich_open();
    assert_eq!(
        swarm.goal().map(|goal| goal.title.as_str()),
        Some("Ship it")
    );
    assert_eq!(
        swarm
            .threads()
            .iter()
            .map(|thread| thread.id.as_str())
            .collect::<Vec<_>>(),
        ["x", "y", "z"]
    );
    assert_eq!(
        swarm
            .profiles()
            .iter()
            .map(|profile| profile.name.as_str())
            .collect::<Vec<_>>(),
        ["swift", "careful", "reader"]
    );
    assert_eq!(swarm.posts(), 2);
    assert_eq!(swarm.budget(), 700);
    assert_eq!(swarm.lead().input, 100);
    assert_eq!(swarm.lead().micros, 40);
    assert_eq!(swarm.spent(), 89);
    assert!(!swarm.broke());
    assert_eq!(
        swarm
            .decisions()
            .iter()
            .map(|decision| decision.key.as_str())
            .collect::<Vec<_>>(),
        ["token-span", "errors"]
    );
    assert_eq!(swarm.span(), Some((10, 26)));
    let Swarm::Open(open) = &swarm else {
        panic!("not open");
    };
    assert_eq!(open.led, 25);
    assert_eq!(swarm.outcome(), None);
    assert_eq!(swarm.seats().len(), 7);
    assert_eq!(swarm.seats().size_hint(), (7, Some(7)));
    assert!(swarm.seat("ghost").is_none());
    let tally = swarm.tally();
    assert_eq!(tally.seats, 7);
    assert_eq!(tally.planned, 1);
    assert_eq!(tally.cast, 1);
    assert_eq!(tally.spawning, 1);
    assert_eq!(tally.active, 1);
    assert_eq!(tally.done, 1);
    assert_eq!(tally.failed, 1);
    assert_eq!(tally.cancelled, 1);
    assert_eq!(tally.live(), 2);
    assert_eq!(tally.ended(), 3);
    assert_eq!(tally.waiting(), 2);

    swarm
        .apply(&line(
            27,
            "user",
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: Some(89),
            },
        ))
        .expect("budget");
    assert!(swarm.broke());
    swarm
        .apply(&line(
            28,
            "user",
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: Some(90),
            },
        ))
        .expect("budget");
    assert!(!swarm.broke());
    swarm
        .apply(&line(
            29,
            "user",
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: Some(80),
            },
        ))
        .expect("budget");
    assert!(swarm.broke());
    assert_eq!(
        swarm.apply(&line(30, "coordinator", spawn("cy", "careful"))),
        Err(Why::Spent)
    );
}

#[test]
fn waiting_views_name_only_unfinished_dependencies() {
    let mut swarm = Swarm::Empty;
    let seats = vec![
        spec("ada", "x"),
        SeatSpec {
            after: vec!["ada".into()],
            ..spec("bo", "x")
        },
    ];
    let picks = [("ada", "swift"), ("bo", "swift")];
    for step in [
        line(1, "coordinator", planned(seats)),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks, 0)),
    ] {
        swarm.apply(&step).expect("setup");
    }
    let bo = swarm.seat("bo").expect("bo");
    assert_eq!(swarm.waits(bo).collect::<Vec<_>>(), ["ada"]);
    assert!(!swarm.ready(bo));
    assert!(!swarm.held(bo));
    swarm
        .apply(&line(4, "coordinator", spawn("ada", "swift")))
        .expect("spawn");
    let bo = swarm.seat("bo").expect("bo");
    assert_eq!(swarm.waits(bo).collect::<Vec<_>>(), ["ada"]);
    assert!(!swarm.ready(bo));
    assert!(!swarm.held(bo));
    swarm.apply(&line(5, "ada", fail(0))).expect("fail");
    let bo = swarm.seat("bo").expect("bo");
    assert_eq!(swarm.waits(bo).collect::<Vec<_>>(), ["ada"]);
    assert!(swarm.held(bo));
    assert!(!swarm.ready(bo));
}

#[test]
fn thread_rolls_count_stages_and_money() {
    let swarm = rich_open();
    let rolls = swarm.rolls();
    assert_eq!(rolls.len(), 3);
    let x = &rolls[0];
    assert_eq!(x.thread.id, "x");
    assert_eq!(x.state, ThreadState::Moving);
    assert_eq!(x.micros, 42);
    assert_eq!(x.tally.seats, 3);
    assert_eq!(x.tally.spawning, 1);
    assert_eq!(x.tally.active, 1);
    assert_eq!(x.tally.done, 1);
    let y = &rolls[1];
    assert_eq!(y.state, ThreadState::Waiting);
    assert_eq!(y.micros, 0);
    assert_eq!(y.tally.planned, 1);
    assert_eq!(y.tally.cast, 1);
    let z = &rolls[2];
    assert_eq!(z.state, ThreadState::Failed);
    assert_eq!(z.micros, 7);
    assert_eq!(z.tally.failed, 1);
    assert_eq!(z.tally.cancelled, 1);

    let mut done_only = Swarm::Empty;
    let picks = [("ada", "swift")];
    for step in [
        line(1, "coordinator", planned(vec![spec("ada", "x")])),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks, 0)),
        line(4, "coordinator", spawn("ada", "swift")),
        line(5, "ada", done(9, None)),
    ] {
        done_only.apply(&step).expect("setup");
    }
    assert_eq!(done_only.rolls()[0].state, ThreadState::Done);
    assert_eq!(done_only.rolls()[0].micros, 9);
    let mut cancelled_only = Swarm::Empty;
    for step in [
        line(1, "coordinator", planned(vec![spec("ada", "x")])),
        line(
            2,
            "user",
            Event::Cancel {
                seat: "ada".into(),
                reason: "Not needed".into(),
            },
        ),
    ] {
        cancelled_only.apply(&step).expect("setup");
    }
    assert_eq!(cancelled_only.rolls()[0].state, ThreadState::Waiting);
}

#[test]
fn phases_distinguish_motion_silence_completion_and_error() {
    assert_eq!(Swarm::Empty.phase(0, 1), Phase::Empty);
    let live_picks = [("ada", "swift"), ("bo", "swift")];
    let mut live = Swarm::Empty;
    for step in [
        line(
            1,
            "coordinator",
            planned(vec![spec("ada", "x"), spec("bo", "x")]),
        ),
        line(2, "coordinator", offer(&live_picks)),
        line(3, "user", confirm(&live_picks, 0)),
        line(10, "coordinator", spawn("ada", "swift")),
        line(15, "coordinator", spawn("bo", "swift")),
        line(
            20,
            "ada",
            Event::Note {
                text: "working".into(),
                tool: None,
                usage: None,
            },
        ),
    ] {
        live.apply(&step).expect("setup");
    }
    assert_eq!(live.phase(25, 5), Phase::Active);
    assert_eq!(live.phase(26, 5), Phase::Stalled);
    let mut cast_only = Swarm::Empty;
    for step in [
        line(
            1,
            "coordinator",
            planned(vec![spec("ada", "x"), spec("bo", "x")]),
        ),
        line(2, "coordinator", offer(&live_picks)),
        line(3, "user", confirm(&live_picks, 0)),
    ] {
        cast_only.apply(&step).expect("setup");
    }
    assert_eq!(cast_only.phase(3, 10), Phase::Spawning);

    let mut finished = Swarm::Empty;
    let picks = [("ada", "swift")];
    for step in [
        line(1, "coordinator", planned(vec![spec("ada", "x")])),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks, 0)),
        line(4, "coordinator", spawn("ada", "swift")),
        line(5, "ada", done(9, None)),
    ] {
        finished.apply(&step).expect("setup");
    }
    assert_eq!(finished.phase(15, 10), Phase::Active);
    assert_eq!(finished.phase(16, 10), Phase::Stalled);

    let mut failed = finished.clone();
    failed
        .apply(&line(
            6,
            "user",
            Event::Close {
                outcome: "done".into(),
            },
        ))
        .expect("close");
    assert_eq!(failed.phase(7, 10), Phase::Complete);
    finished
        .apply(&line(
            6,
            "user",
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: Some(5),
            },
        ))
        .expect("budget");
    assert!(finished.broke());
    assert_eq!(finished.phase(6, 10), Phase::Active);

    let mut failure = Swarm::Empty;
    for step in [
        line(1, "coordinator", planned(vec![spec("ada", "x")])),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks, 0)),
        line(4, "coordinator", spawn("ada", "swift")),
        line(5, "ada", fail(0)),
        line(
            6,
            "coordinator",
            Event::Close {
                outcome: "failed".into(),
            },
        ),
    ] {
        failure.apply(&step).expect("setup");
    }
    assert_eq!(failure.phase(7, 10), Phase::Error);
    let mut mixed = Swarm::Empty;
    for step in [
        line(
            1,
            "coordinator",
            planned(vec![spec("ada", "x"), spec("bo", "x")]),
        ),
        line(2, "coordinator", offer(&live_picks)),
        line(3, "user", confirm(&live_picks, 0)),
        line(4, "coordinator", spawn("ada", "swift")),
        line(5, "coordinator", spawn("bo", "swift")),
        line(6, "ada", done(0, None)),
        line(7, "bo", fail(0)),
        line(
            8,
            "coordinator",
            Event::Close {
                outcome: "mixed".into(),
            },
        ),
    ] {
        mixed.apply(&step).expect("setup");
    }
    assert_eq!(mixed.phase(9, 10), Phase::Complete);
}

#[test]
fn a_pick_left_out_of_the_offer_is_not_ready() {
    let picks = [("ada", "swift")];
    let mut swarm = Swarm::Empty;
    for step in [
        line(1, "coordinator", planned(vec![spec("ada", "x")])),
        line(2, "coordinator", offer(&picks)),
    ] {
        swarm.apply(&step).expect("setup");
    }
    assert_eq!(swarm.phase(2, 10), Phase::Preflight);
    let reader = profiles()[2].clone();
    swarm
        .apply(&line(
            3,
            "coordinator",
            Event::Offer(Offer {
                profiles: vec![reader],
                picks: BTreeMap::new(),
            }),
        ))
        .expect("offer");
    assert_eq!(swarm.phase(3, 10), Phase::Planning);
}

#[test]
fn next_change_is_the_first_time_a_live_swarm_can_go_quiet() {
    let mut swarm = Swarm::Empty;
    let picks = [("ada", "swift"), ("bo", "swift")];
    for step in [
        line(
            1,
            "coordinator",
            planned(vec![spec("ada", "x"), spec("bo", "x")]),
        ),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks, 0)),
        line(10, "coordinator", spawn("ada", "swift")),
        line(15, "coordinator", spawn("bo", "swift")),
        line(
            20,
            "ada",
            Event::Note {
                text: "working".into(),
                tool: None,
                usage: None,
            },
        ),
    ] {
        swarm.apply(&step).expect("setup");
    }
    assert_eq!(swarm.next_change(19, 5), Some(21));
    assert_eq!(swarm.next_change(20, 5), Some(21));
    assert_eq!(swarm.next_change(21, 5), Some(26));
    swarm.apply(&line(22, "ada", done(0, None))).expect("done");
    assert_eq!(swarm.next_change(22, 5), Some(28));
    swarm.apply(&line(23, "bo", done(0, None))).expect("done");
    assert_eq!(swarm.next_change(23, 5), Some(29));
    assert_eq!(swarm.next_change(29, 5), None);
    assert_eq!(Swarm::Empty.next_change(0, 1), None);
}

#[test]
fn digest_prints_open_and_closed_states_without_clocks() {
    assert_eq!(Swarm::Empty.digest(), "empty");
    let mut swarm = rich_open();
    assert_eq!(
        swarm.digest(),
        "open posts=2 budget=700 lead=40 decided=token-span,errors threads=x,y,z profiles=swift,careful,reader [ada@x#1?swift{edit}<bo>|src/ada.rs|!$12:active(swift);bo@x#1?careful{}<>|src/bo.rs|!$30:done(careful)+;cy@y#0?careful{}<>||$0:cast(careful);dee@y#0?-{}<>||$0:planned;eli@z#0?swift{}<>||$7:failed(swift);cam@z#0?swift{}<>||$0:cancelled(-);gus@x#0?swift{}<>||$0:spawning(swift)]"
    );
    swarm
        .apply(&line(
            27,
            "coordinator",
            Event::Close {
                outcome: "Finished.".into(),
            },
        ))
        .expect("close");
    assert_eq!(swarm.outcome(), Some("Finished."));
    assert_eq!(swarm.span(), Some((10, 27)));
    assert_eq!(
        swarm.digest(),
        "closed posts=2 budget=700 lead=40 decided=token-span,errors threads=x,y,z [ada@x#1$12:cancelled(swift);bo@x#1$30:done(careful)+;cy@y#0$0:cancelled(-);dee@y#0$0:cancelled(-);eli@z#0$7:failed(swift);cam@z#0$0:cancelled(-);gus@x#0$0:cancelled(swift)]"
    );
}

#[test]
fn settled_views_keep_the_facts_the_seat_ended_with() {
    let mut swarm = rich_open();
    swarm
        .apply(&line(
            27,
            "user",
            Event::Close {
                outcome: "done".into(),
            },
        ))
        .expect("close");
    let bo = swarm.seat("bo").expect("bo");
    assert_eq!(bo.name(), "bo");
    assert_eq!(bo.thread(), "x");
    assert_eq!(bo.task(), "Work for bo");
    assert_eq!(bo.needs(), &[] as &[String]);
    assert_eq!(bo.after(), &[] as &[String]);
    assert_eq!(bo.owns(), ["src/bo.rs"]);
    assert_eq!(bo.check(), "cargo test");
    assert_eq!(bo.usage().micros, 30);
    assert_eq!(bo.said(), 1);
    assert_eq!(bo.stage(), Stage::Done);
    assert_eq!(bo.profile(), Some("careful"));
    assert_eq!(bo.heard(), Some(16));
    assert_eq!(bo.checked(), Some(Checked { exit: 0, ms: 30 }));
    assert!(bo.pick().is_none());
}
