use std::collections::BTreeMap;

use swarm_tape::chaos::{Chaos, profiles};
use swarm_tape::event::overlap;
use swarm_tape::{
    Actor, Checked, Ended, Event, Goal, Line, Offer, Phase, Pick, Plan, PlanFault, Reel, SeatSpec,
    SeatView, Stage, Swarm, Thread, Usage, Verdict, Why,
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
        task: "work".into(),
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
            line: String::new(),
        },
        threads: ["x", "y"]
            .iter()
            .map(|id| Thread {
                id: (*id).into(),
                title: (*id).into(),
                goal: String::new(),
            })
            .collect(),
        seats,
    })
}

fn plan(seats: &[(&str, &str, &[&str])]) -> Event {
    planned(
        seats
            .iter()
            .map(|(name, thread, needs)| SeatSpec {
                needs: needs.iter().map(|need| (*need).to_owned()).collect(),
                ..spec(name, thread)
            })
            .collect(),
    )
}

fn note(text: &str) -> Event {
    Event::Note {
        text: text.into(),
        tool: None,
        usage: None,
    }
}

fn spent(micros: u64) -> Event {
    Event::Note {
        text: "Working".into(),
        tool: None,
        usage: Some(Usage {
            micros,
            ..Usage::default()
        }),
    }
}

fn done(check: Option<i32>) -> Event {
    Event::Done {
        summary: "ok".into(),
        check: check.map(|exit| Checked { exit, ms: 5 }),
        usage: None,
    }
}

fn fail() -> Event {
    Event::Fail {
        error: "boom".into(),
        usage: None,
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
                        why: String::new(),
                    },
                )
            })
            .collect(),
    })
}

fn confirm(cast: &[(&str, &str)]) -> Event {
    Event::Confirm {
        cast: cast
            .iter()
            .map(|(seat, profile)| ((*seat).to_owned(), (*profile).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        budget: None,
    }
}

fn spawn(seat: &str, profile: &str) -> Event {
    Event::Spawn {
        seat: seat.into(),
        profile: profile.into(),
        model: "m".into(),
    }
}

fn running() -> Swarm {
    let mut swarm = Swarm::Empty;
    for step in [
        line(
            1,
            "coordinator",
            plan(&[("ada", "x", &["edit"]), ("bo", "y", &[])]),
        ),
        line(
            2,
            "coordinator",
            offer(&[("ada", "careful"), ("bo", "reader")]),
        ),
        line(3, "user", confirm(&[("ada", "careful"), ("bo", "reader")])),
        line(4, "coordinator", spawn("ada", "careful")),
    ] {
        swarm.apply(&step).expect("setup line");
    }
    swarm
}

fn stage(swarm: &Swarm, seat: &str) -> Stage {
    swarm.seat(seat).expect("seat").stage()
}

#[test]
fn only_a_coordinator_plan_opens_a_tape() {
    let mut swarm = Swarm::Empty;
    assert_eq!(swarm.apply(&line(1, "user", plan(&[]))), Err(Why::Actor));
    assert_eq!(
        swarm.apply(&line(1, "coordinator", spawn("ada", "swift"))),
        Err(Why::NotOpen)
    );
    assert_eq!(swarm, Swarm::Empty);
    assert_eq!(swarm.apply(&line(1, "coordinator", plan(&[]))), Ok(()));
    assert_eq!(swarm.phase(1, 1000), Phase::Planning);
}

#[test]
fn a_plan_must_be_well_formed() {
    let mut swarm = Swarm::Empty;
    let faults = [
        (plan(&[("ada", "nowhere", &[])]), PlanFault::UnknownThread),
        (
            plan(&[("ada", "x", &[]), ("ada", "y", &[])]),
            PlanFault::DuplicateSeat,
        ),
        (plan(&[("user", "x", &[])]), PlanFault::ReservedName),
        (plan(&[("a b", "x", &[])]), PlanFault::BadName),
    ];
    for (event, fault) in faults {
        assert_eq!(
            swarm.apply(&line(1, "coordinator", event)),
            Err(Why::Plan(fault))
        );
    }
}

#[test]
fn no_spawn_without_the_users_confirm() {
    let mut swarm = Swarm::Empty;
    swarm
        .apply(&line(1, "coordinator", plan(&[("ada", "x", &[])])))
        .expect("plan");
    swarm
        .apply(&line(2, "coordinator", offer(&[("ada", "swift")])))
        .expect("offer");
    assert_eq!(swarm.phase(2, 1000), Phase::Preflight);
    assert_eq!(
        swarm.apply(&line(3, "coordinator", spawn("ada", "swift"))),
        Err(Why::NotCast)
    );
    assert_eq!(
        swarm.apply(&line(3, "coordinator", confirm(&[("ada", "swift")]))),
        Err(Why::Actor)
    );
    assert_eq!(
        swarm.apply(&line(3, "ada", confirm(&[("ada", "swift")]))),
        Err(Why::Actor)
    );
    swarm
        .apply(&line(4, "user", confirm(&[("ada", "careful")])))
        .expect("confirm");
    assert_eq!(
        swarm.apply(&line(5, "coordinator", spawn("ada", "swift"))),
        Err(Why::WrongProfile)
    );
    assert_eq!(
        swarm.apply(&line(6, "coordinator", spawn("ada", "careful"))),
        Ok(())
    );
    assert_eq!(
        swarm.apply(&line(7, "coordinator", spawn("ada", "careful"))),
        Err(Why::Started)
    );
    assert_eq!(
        swarm.apply(&line(8, "user", confirm(&[("ada", "swift")]))),
        Err(Why::Started)
    );
    assert_eq!(swarm.phase(8, 1000), Phase::Spawning);
}

#[test]
fn a_profile_must_have_the_tools_a_seat_needs() {
    let mut swarm = Swarm::Empty;
    swarm
        .apply(&line(1, "coordinator", plan(&[("ada", "x", &["edit"])])))
        .expect("plan");
    assert_eq!(
        swarm.apply(&line(2, "coordinator", offer(&[("ada", "reader")]))),
        Err(Why::MissingTool)
    );
    swarm
        .apply(&line(2, "coordinator", offer(&[("ada", "swift")])))
        .expect("offer");
    assert_eq!(
        swarm.apply(&line(3, "user", confirm(&[("ada", "reader")]))),
        Err(Why::MissingTool)
    );
    assert_eq!(
        swarm.apply(&line(3, "user", confirm(&[("ada", "nobody")]))),
        Err(Why::UnknownProfile)
    );
}

#[test]
fn a_seat_runs_once_and_ends_for_good() {
    let mut swarm = running();
    assert_eq!(stage(&swarm, "ada"), Stage::Spawning);
    swarm.apply(&line(5, "ada", note("Reading"))).expect("note");
    assert_eq!(stage(&swarm, "ada"), Stage::Active);
    assert_eq!(swarm.seat("ada").expect("seat").doing(), "Reading");
    assert_eq!(swarm.phase(5, 1000), Phase::Active);
    swarm.apply(&line(6, "ada", done(None))).expect("done");
    let ended = swarm.clone();
    for late in [
        line(7, "ada", note("more")),
        line(7, "ada", fail()),
        line(
            7,
            "ada",
            Event::Post {
                to: Actor::Coordinator,
                body: "hi".into(),
            },
        ),
        line(
            7,
            "user",
            Event::Cancel {
                seat: "ada".into(),
                reason: String::new(),
            },
        ),
        line(7, "coordinator", spawn("ada", "careful")),
    ] {
        assert!(swarm.apply(&late).is_err());
        assert_eq!(swarm, ended);
    }
}

#[test]
fn only_the_seat_itself_reports_its_work() {
    let mut swarm = running();
    assert_eq!(swarm.apply(&line(5, "bo", note("x"))), Err(Why::NotLive));
    assert_eq!(
        swarm.apply(&line(5, "coordinator", done(None))),
        Err(Why::Actor)
    );
    assert_eq!(swarm.apply(&line(5, "user", note("x"))), Err(Why::Actor));
    assert_eq!(
        swarm.apply(&line(5, "ghost", note("x"))),
        Err(Why::UnknownSeat)
    );
    assert_eq!(
        swarm.apply(&line(
            5,
            "ada",
            Event::Post {
                to: Actor::from("ghost"),
                body: "x".into()
            }
        )),
        Err(Why::UnknownSeat)
    );
}

#[test]
fn close_cancels_whatever_still_runs() {
    let mut swarm = running();
    assert_eq!(
        swarm.apply(&line(
            5,
            "ada",
            Event::Close {
                outcome: String::new()
            }
        )),
        Err(Why::Actor)
    );
    swarm
        .apply(&line(
            6,
            "user",
            Event::Close {
                outcome: "enough".into(),
            },
        ))
        .expect("close");
    let Swarm::Closed(closed) = &swarm else {
        panic!("not closed");
    };
    assert!(matches!(
        &closed.seats[0].how,
        Ended::Cancelled { run: Some(run), .. } if run.profile == "careful"
    ));
    assert!(matches!(
        &closed.seats[1].how,
        Ended::Cancelled { run: None, .. }
    ));
    assert_eq!(swarm.phase(7, 1000), Phase::Complete);
    assert_eq!(
        swarm.apply(&line(8, "coordinator", plan(&[]))),
        Err(Why::Closed)
    );
}

#[test]
fn a_replan_cannot_unplan_history() {
    let mut swarm = running();
    assert_eq!(
        swarm.apply(&line(
            5,
            "coordinator",
            Event::Plan(Plan {
                goal: Goal {
                    title: "New".into(),
                    line: String::new()
                },
                threads: vec![Thread {
                    id: "y".into(),
                    title: "y".into(),
                    goal: String::new()
                }],
                seats: Vec::new(),
            })
        )),
        Err(Why::Plan(PlanFault::Strands))
    );
    swarm
        .apply(&line(
            6,
            "coordinator",
            plan(&[("cy", "y", &[]), ("bo", "x", &["edit"])]),
        ))
        .expect("replan");
    let names: Vec<&str> = swarm.seats().map(|seat| seat.name()).collect();
    assert_eq!(names, ["cy", "bo", "ada"]);
    assert_eq!(stage(&swarm, "ada"), Stage::Spawning);
    assert_eq!(stage(&swarm, "bo"), Stage::Planned);
    assert_eq!(swarm.seat("bo").expect("seat").thread(), "x");
    assert!(swarm.seat("bo").expect("seat").pick().is_none());
    assert_eq!(swarm.phase(6, 1000), Phase::Planning);
}

#[test]
fn stalled_is_derived_from_the_clock() {
    let mut swarm = running();
    swarm
        .apply(&line(1000, "ada", note("Building")))
        .expect("note");
    assert_eq!(swarm.phase(1500, 1000), Phase::Active);
    assert_eq!(swarm.next_change(1500, 1000), Some(2001));
    assert_eq!(swarm.phase(2001, 1000), Phase::Stalled);
    swarm.apply(&line(2500, "ada", fail())).expect("fail");
    swarm
        .apply(&line(
            2600,
            "coordinator",
            Event::Cancel {
                seat: "bo".into(),
                reason: String::new(),
            },
        ))
        .expect("cancel");
    assert_eq!(swarm.phase(2700, 1000), Phase::Error);
}

fn cast_of(seats: Vec<SeatSpec>) -> Swarm {
    let names: Vec<String> = seats.iter().map(|seat| seat.name.clone()).collect();
    let picks: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "swift")).collect();
    let mut swarm = Swarm::Empty;
    for step in [
        line(1, "coordinator", planned(seats)),
        line(2, "coordinator", offer(&picks)),
        line(3, "user", confirm(&picks)),
    ] {
        swarm.apply(&step).expect("setup line");
    }
    swarm
}

#[test]
fn a_seat_waits_for_the_seats_it_names() {
    let mut swarm = cast_of(vec![
        spec("ada", "x"),
        SeatSpec {
            after: vec!["ada".into()],
            ..spec("bo", "x")
        },
    ]);
    let bo = line(9, "coordinator", spawn("bo", "swift"));
    assert_eq!(swarm.apply(&bo), Err(Why::Waits));
    let waiting = swarm.seat("bo").expect("seat");
    assert_eq!(swarm.waits(waiting).collect::<Vec<_>>(), ["ada"]);
    assert!(!swarm.ready(waiting) && !swarm.held(waiting));
    swarm
        .apply(&line(4, "coordinator", spawn("ada", "swift")))
        .expect("spawn");
    assert_eq!(swarm.apply(&bo), Err(Why::Waits));
    let mut failed = swarm.clone();
    failed.apply(&line(5, "ada", fail())).expect("fail");
    assert_eq!(failed.apply(&bo), Err(Why::Waits));
    assert!(failed.held(failed.seat("bo").expect("seat")));
    assert_eq!(failed.phase(6, 1000), Phase::Error);
    swarm.apply(&line(5, "ada", done(None))).expect("done");
    assert!(swarm.ready(swarm.seat("bo").expect("seat")));
    assert_eq!(swarm.apply(&bo), Ok(()));
}

#[test]
fn a_plan_orders_the_seats_that_share_a_path() {
    let owner = |name: &str, path: &str, after: &[&str]| SeatSpec {
        owns: vec![path.into()],
        after: after.iter().map(|name| (*name).to_owned()).collect(),
        ..spec(name, "x")
    };
    let faults = [
        (
            vec![owner("ada", "src/", &[]), owner("bo", "src/lexer.rs", &[])],
            PlanFault::Collides,
        ),
        (
            vec![owner("ada", "src", &["bo"]), owner("bo", "src/", &["ada"])],
            PlanFault::Loops,
        ),
        (vec![owner("ada", "src/", &["ada"])], PlanFault::Loops),
        (
            vec![owner("ada", "src/", &["ghost"])],
            PlanFault::UnknownAfter,
        ),
        (vec![owner("ada", "/etc/hosts", &[])], PlanFault::BadPath),
        (vec![owner("ada", "src/../etc", &[])], PlanFault::BadPath),
        (vec![owner("ada", "//", &[])], PlanFault::BadPath),
    ];
    for (seats, fault) in faults {
        let mut swarm = Swarm::Empty;
        assert_eq!(
            swarm.apply(&line(1, "coordinator", planned(seats))),
            Err(Why::Plan(fault))
        );
        assert_eq!(swarm, Swarm::Empty);
    }
    let mut swarm = cast_of(vec![
        owner("ada", "src/", &[]),
        owner("bo", "src/lexer.rs", &["ada"]),
        owner("cy", "srcs/lexer.rs", &[]),
    ]);
    swarm
        .apply(&line(4, "coordinator", spawn("ada", "swift")))
        .expect("spawn");
    let rival = planned(vec![
        owner("ada", "docs/", &[]),
        owner("bo", "src/lexer.rs", &["ada"]),
        owner("dee", "src/parser.rs", &[]),
    ]);
    let before = swarm.clone();
    assert_eq!(
        swarm.apply(&line(5, "coordinator", rival.clone())),
        Err(Why::Plan(PlanFault::Collides))
    );
    assert_eq!(swarm, before);
    assert_eq!(swarm.seat("ada").expect("seat").owns(), ["src/"]);
    swarm.apply(&line(6, "ada", done(None))).expect("done");
    assert_eq!(swarm.apply(&line(7, "coordinator", rival)), Ok(()));
    assert_eq!(swarm.seat("ada").expect("seat").owns(), ["src/"]);
}

#[test]
fn a_checked_seat_is_done_only_with_a_passing_check() {
    let mut swarm = cast_of(vec![
        SeatSpec {
            check: "cargo test".into(),
            ..spec("ada", "x")
        },
        spec("bo", "x"),
    ]);
    for seat in ["ada", "bo"] {
        swarm
            .apply(&line(4, "coordinator", spawn(seat, "swift")))
            .expect("spawn");
    }
    assert_eq!(
        swarm.apply(&line(5, "ada", done(None))),
        Err(Why::Unchecked)
    );
    assert_eq!(
        swarm.apply(&line(5, "ada", done(Some(1)))),
        Err(Why::Unchecked)
    );
    assert_eq!(stage(&swarm, "ada"), Stage::Spawning);
    assert_eq!(swarm.apply(&line(6, "ada", done(Some(0)))), Ok(()));
    assert_eq!(
        swarm.seat("ada").expect("seat").checked(),
        Some(Checked { exit: 0, ms: 5 })
    );
    assert_eq!(swarm.apply(&line(7, "bo", done(None))), Ok(()));
    assert_eq!(swarm.seat("bo").expect("seat").checked(), None);
    assert_eq!(
        swarm.apply(&line(8, "ada", done(Some(0)))),
        Err(Why::NotLive)
    );
}

#[test]
fn nothing_spawns_past_the_budget_the_user_set() {
    let mut swarm = Swarm::Empty;
    let cast = [("ada", "swift"), ("bo", "swift"), ("cy", "swift")];
    let budget = |budget| Event::Confirm {
        cast: BTreeMap::new(),
        budget: Some(budget),
    };
    for step in [
        line(
            1,
            "coordinator",
            plan(&[("ada", "x", &[]), ("bo", "x", &[]), ("cy", "y", &[])]),
        ),
        line(2, "coordinator", offer(&cast)),
        line(3, "user", confirm(&cast)),
        line(4, "user", budget(100)),
        line(5, "coordinator", spawn("ada", "swift")),
        line(6, "ada", spent(60)),
        line(7, "coordinator", spent(39)),
        line(8, "coordinator", spawn("bo", "swift")),
        line(9, "bo", spent(1)),
    ] {
        swarm.apply(&step).expect("setup line");
    }
    assert_eq!((swarm.budget(), swarm.spent()), (100, 100));
    assert_eq!(swarm.rolls()[0].micros, 61);
    let cy = line(10, "coordinator", spawn("cy", "swift"));
    assert_eq!(swarm.apply(&cy), Err(Why::Spent));
    assert_eq!(
        swarm.apply(&line(10, "coordinator", budget(500))),
        Err(Why::Actor)
    );
    assert_eq!(
        swarm.apply(&line(
            10,
            "user",
            Event::Confirm {
                cast: BTreeMap::new(),
                budget: None
            }
        )),
        Err(Why::Nothing)
    );
    swarm.apply(&line(11, "ada", done(None))).expect("done");
    swarm.apply(&line(12, "bo", fail())).expect("fail");
    assert_eq!(swarm.phase(13, 1000), Phase::Stalled);
    swarm.apply(&line(14, "user", budget(101))).expect("raise");
    assert_eq!(swarm.apply(&cy), Ok(()));
    swarm.apply(&line(15, "user", budget(0))).expect("lift");
    assert!(!swarm.broke());
}

#[test]
fn a_decision_is_kept_under_its_key() {
    let mut swarm = running();
    let decide = |key: &str, text: &str| Event::Decide {
        key: key.into(),
        text: text.into(),
    };
    assert_eq!(
        swarm.apply(&line(5, "bo", decide("span", "Tokens carry a span."))),
        Err(Why::NotLive)
    );
    assert_eq!(
        swarm.apply(&line(5, "ada", decide("a key", "x"))),
        Err(Why::BadKey)
    );
    assert_eq!(
        swarm.apply(&line(5, "ada", decide("span", "  "))),
        Err(Why::Nothing)
    );
    for (at, by, text) in [
        (6, "coordinator", "Tokens carry a span."),
        (7, "user", "Errors name the line."),
        (8, "ada", "Spans are byte offsets."),
    ] {
        let key = if by == "user" { "errors" } else { "span" };
        swarm
            .apply(&line(at, by, decide(key, text)))
            .expect("decide");
    }
    let kept: Vec<(&str, &str, &str)> = swarm
        .decisions()
        .iter()
        .map(|known| (known.key.as_str(), known.by.as_str(), known.text.as_str()))
        .collect();
    assert_eq!(
        kept,
        [
            ("span", "ada", "Spans are byte offsets."),
            ("errors", "user", "Errors name the line.")
        ]
    );
    assert_eq!(stage(&swarm, "ada"), Stage::Active);
    assert_eq!(swarm.posts(), 0);
}

fn check(swarm: &Swarm) {
    let tally = swarm.tally();
    assert_eq!(
        tally.planned
            + tally.cast
            + tally.spawning
            + tally.active
            + tally.done
            + tally.failed
            + tally.cancelled,
        tally.seats
    );
    assert_eq!(
        usize::try_from(tally.seats).expect("count"),
        swarm.seats().len()
    );
    let threads = swarm.threads();
    let mut names: Vec<&str> = swarm.seats().map(|seat| seat.name()).collect();
    for seat in swarm.seats() {
        assert!(threads.iter().any(|thread| thread.id == seat.thread()));
        if seat.stage().live() || seat.stage() == Stage::Done || seat.stage() == Stage::Failed {
            assert!(seat.run().is_some());
        }
        if seat.run().is_some() {
            for dep in seat.after() {
                assert_eq!(swarm.seat(dep).map(SeatView::stage), Some(Stage::Done));
            }
        }
        if seat.stage() == Stage::Done && !seat.check().is_empty() {
            assert!(seat.checked().is_some_and(|check| check.passed()));
        }
    }
    let live: Vec<SeatView<'_>> = swarm.seats().filter(|seat| seat.stage().live()).collect();
    for (at, seat) in live.iter().enumerate() {
        for other in &live[..at] {
            let shared = seat
                .owns()
                .iter()
                .any(|mine| other.owns().iter().any(|theirs| overlap(mine, theirs)));
            assert!(!shared, "{} and {} share a path", seat.name(), other.name());
        }
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), swarm.seats().len());
    if matches!(swarm, Swarm::Closed(_)) {
        assert_eq!(tally.live() + tally.waiting(), 0);
    }
}

#[test]
fn every_prefix_of_every_tape_keeps_the_invariants() {
    for seed in 0..400 {
        let tape = Chaos::new(seed).tape(160);
        let mut swarm = Swarm::Empty;
        let mut consent: BTreeMap<String, String> = BTreeMap::new();
        for step in &tape {
            let before = swarm.clone();
            match swarm.apply(step) {
                Err(_) => assert_eq!(swarm, before),
                Ok(()) => {
                    if let (Actor::User, Event::Confirm { cast, .. }) = (&step.by, &step.e) {
                        consent.extend(cast.clone());
                    }
                    if matches!(step.e, Event::Spawn { .. }) {
                        assert!(!before.broke());
                    }
                    for seat in before.seats() {
                        if let Some((_, how)) = seat.ended() {
                            let after = swarm.seat(seat.name()).expect("ended seats stay");
                            assert_eq!(after.ended().map(|(_, how)| how), Some(how));
                        } else if seat.stage().live() {
                            let after = swarm.seat(seat.name()).expect("live seats stay");
                            assert!(after.stage().live() || after.stage().ended());
                            assert_eq!(
                                after.run().map(|run| &run.profile),
                                seat.run().map(|run| &run.profile)
                            );
                        }
                    }
                }
            }
            check(&swarm);
            for seat in swarm.seats() {
                if let Some(run) = seat.run() {
                    assert_eq!(consent.get(seat.name()), Some(&run.profile));
                }
            }
        }
    }
}

#[test]
fn replay_is_exact_at_every_line() {
    for seed in 0..60 {
        let tape = Chaos::new(seed).tape(300);
        let mut reel = Reel::with_stride(7);
        let mut bytes = Vec::new();
        for step in &tape {
            step.write(&mut bytes);
        }
        for chunk in bytes.chunks(1 + usize::try_from(seed).expect("seed") * 13) {
            reel.feed(chunk);
        }
        assert_eq!(reel.len(), tape.len());
        let mut swarm = Swarm::Empty;
        for (at, step) in tape.iter().enumerate() {
            assert_eq!(reel.at(at), swarm);
            let verdict = match swarm.apply(step) {
                Ok(()) => Verdict::Applied,
                Err(why) => Verdict::Rejected(why),
            };
            assert_eq!(reel.rows()[at].verdict, verdict);
        }
        assert_eq!(reel.live(), &swarm);
        assert_eq!(reel.at(tape.len()), swarm);
        assert_eq!(Swarm::fold(&tape), swarm);
    }
}

#[test]
fn a_torn_line_costs_only_itself() {
    let whole = line(1, "coordinator", plan(&[("ada", "x", &[])])).to_bytes();
    let next = line(2, "coordinator", offer(&[("ada", "swift")])).to_bytes();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&whole);
    bytes.extend_from_slice(&whole[..whole.len() / 2]);
    bytes.extend_from_slice(&next);
    bytes.extend_from_slice(b"not json at all\n");
    bytes.extend_from_slice(&next[..10]);
    let reel = Reel::from_bytes(&bytes);
    let verdicts: Vec<Verdict> = reel.rows().iter().map(|row| row.verdict).collect();
    assert_eq!(
        verdicts,
        [Verdict::Applied, Verdict::Applied, Verdict::Garbled]
    );
    assert_eq!(reel.pending(), 10);
    assert!(matches!(reel.live(), Swarm::Open(open) if open.seats[0].pick.is_some()));
}

#[test]
fn beats_skip_notes_and_rejections() {
    let mut reel = Reel::default();
    let mut bytes = Vec::new();
    for step in [
        line(1, "coordinator", plan(&[("ada", "x", &[])])),
        line(2, "coordinator", offer(&[("ada", "swift")])),
        line(3, "user", confirm(&[("ada", "swift")])),
        line(4, "coordinator", spawn("ada", "swift")),
        line(5, "ada", note("a")),
        line(6, "ghost", note("b")),
        line(
            7,
            "ada",
            Event::Post {
                to: Actor::Coordinator,
                body: "c".into(),
            },
        ),
    ] {
        step.write(&mut bytes);
    }
    reel.feed(&bytes);
    assert_eq!(reel.beats(), [0, 1, 2, 3, 6]);
    assert_eq!(reel.rows_through(0), 0);
    assert_eq!(reel.rows_through(4), 4);
    assert_eq!(reel.rows_through(5), 7);
    assert_eq!(reel.beat_before(7), 5);
    assert_eq!(reel.beat_before(5), 4);
    assert!(matches!(
        reel.at(reel.rows_through(4))
            .seat("ada")
            .map(|seat| seat.stage()),
        Some(Stage::Spawning)
    ));
}

#[test]
fn chaos_reaches_every_stage_and_every_verdict() {
    let mut stages = std::collections::BTreeSet::new();
    let mut reasons = std::collections::BTreeSet::new();
    let (mut closed, mut applied, mut rejected, mut depth) = (0, 0, 0, 0);
    let (mut ordered, mut proved, mut decided, mut capped) = (0, 0, 0, 0);
    for seed in 0..400 {
        let tape = Chaos::new(seed).tape(160);
        let mut swarm = Swarm::Empty;
        for step in &tape {
            match swarm.apply(step) {
                Ok(()) => applied += 1,
                Err(why) => {
                    rejected += 1;
                    reasons.insert(format!("{why:?}"));
                }
            }
            stages.extend(swarm.seats().map(|seat| format!("{:?}", seat.stage())));
        }
        ordered += swarm
            .seats()
            .filter(|seat| seat.run().is_some() && !seat.after().is_empty())
            .count();
        proved += swarm
            .seats()
            .filter(|seat| seat.checked().is_some_and(|check| check.passed()))
            .count();
        decided += swarm.decisions().len();
        capped += usize::from(swarm.budget() > 0);
        closed += usize::from(matches!(swarm, Swarm::Closed(_)));
        depth += tape
            .iter()
            .scan(Swarm::Empty, |swarm, step| {
                let _ = swarm.apply(step);
                Some(matches!(swarm, Swarm::Open(_)))
            })
            .filter(|open| *open)
            .count();
    }
    assert_eq!(stages.len(), 7, "{stages:?}");
    for reason in [
        "Waits",
        "Spent",
        "Unchecked",
        "BadKey",
        "Plan(BadPath)",
        "Plan(UnknownAfter)",
        "Plan(Loops)",
        "Plan(Collides)",
    ] {
        assert!(reasons.contains(reason), "{reason} in {reasons:?}");
    }
    assert!(
        ordered > 40 && proved > 40 && decided > 100 && capped > 40,
        "{ordered} {proved} {decided} {capped}"
    );
    assert!(closed > 40, "{closed}");
    assert!(applied > 20_000 && rejected > 5_000, "{applied} {rejected}");
    assert!(depth > 400 * 80, "{depth}");
}
