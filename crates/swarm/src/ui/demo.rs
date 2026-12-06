use std::collections::BTreeMap;

use swarm_tape::{
    Actor, Checked, Event, Goal, Line, Ms, Offer, Pick, Plan, Profile, SeatSpec, Thread, Typical,
    Usage,
};

const MILLIS: Ms = 1000;
const FINISHED_AGO: Ms = 90 * MILLIS;
const BUDGET: u64 = 2_000_000;
const RAISED: u64 = 5_000_000;

struct Script {
    at: Ms,
    lines: Vec<Line>,
}

impl Script {
    fn say(&mut self, after_secs: Ms, by: &str, e: Event) {
        self.at += after_secs * MILLIS;
        self.lines.push(Line {
            t: self.at,
            by: Actor::from(by),
            e,
        });
    }

    fn note(&mut self, after: Ms, seat: &str, tool: &str, text: &str) {
        self.say(
            after,
            seat,
            Event::Note {
                text: text.into(),
                tool: Some(tool.into()),
                usage: None,
            },
        );
    }

    fn meter(&mut self, after: Ms, who: &str, tool: &str, text: &str, usage: Usage) {
        self.say(
            after,
            who,
            Event::Note {
                text: text.into(),
                tool: Some(tool.into()),
                usage: Some(usage),
            },
        );
    }

    fn post(&mut self, after: Ms, from: &str, to: &str, body: &str) {
        self.say(
            after,
            from,
            Event::Post {
                to: Actor::from(to),
                body: body.into(),
            },
        );
    }

    fn spawn(&mut self, after: Ms, seat: &str, profile: &str, model: &str) {
        self.say(
            after,
            "coordinator",
            Event::Spawn {
                seat: seat.into(),
                profile: profile.into(),
                model: model.into(),
            },
        );
    }

    fn decide(&mut self, after: Ms, by: &str, key: &str, text: &str) {
        self.say(
            after,
            by,
            Event::Decide {
                key: key.into(),
                text: text.into(),
            },
        );
    }

    fn done(&mut self, after: Ms, seat: &str, summary: &str, check: Option<Checked>, usage: Usage) {
        self.say(
            after,
            seat,
            Event::Done {
                summary: summary.into(),
                check,
                usage: Some(usage),
            },
        );
    }
}

fn spend(micros: u64, input: u64, output: u64, cached: u64) -> Usage {
    Usage {
        input,
        output,
        cache_read: cached,
        cache_write: 0,
        micros,
    }
}

fn passed(ms: Ms) -> Option<Checked> {
    Some(Checked { exit: 0, ms })
}

fn thread(id: &str, title: &str, goal: &str) -> Thread {
    Thread {
        id: id.into(),
        title: title.into(),
        goal: goal.into(),
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn seat(
    name: &str,
    thread: &str,
    task: &str,
    needs: &[&str],
    after: &[&str],
    owns: &[&str],
    check: &str,
) -> SeatSpec {
    SeatSpec {
        name: name.into(),
        thread: thread.into(),
        task: task.into(),
        needs: names(needs),
        after: names(after),
        owns: names(owns),
        check: check.into(),
    }
}

fn profile(
    name: &str,
    model: &str,
    tools: Option<&[&str]>,
    about: &str,
    typical: Option<Typical>,
) -> Profile {
    Profile {
        name: name.into(),
        model: model.into(),
        tools: tools.map(names),
        about: about.into(),
        typical,
    }
}

fn plan(seats: Vec<SeatSpec>) -> Event {
    Event::Plan(Plan {
        goal: Goal {
            title: "Give the parser readable errors".into(),
            line: "Audit the failures, rewrite the messages, prove them on the fixtures.".into(),
        },
        threads: vec![
            thread(
                "errors",
                "Errors that name the problem",
                "Every failure says which token, which line, and what was expected.",
            ),
            thread(
                "fixtures",
                "Fixtures that hold the line",
                "A golden file per failure, checked on every run.",
            ),
            thread(
                "docs",
                "Notes for the next reader",
                "The change is written down where the next maintainer will look.",
            ),
        ],
        seats,
    })
}

fn seats(replanned: bool) -> Vec<SeatSpec> {
    let mut seats = vec![
        seat(
            "auditor",
            "errors",
            "List every way the parser fails today",
            &["read", "grep"],
            &[],
            &[],
            "",
        ),
        seat(
            "lexer",
            "errors",
            "Carry line and column on every token",
            &["edit"],
            &[],
            &["src/lexer.rs"],
            "cargo test lexer",
        ),
        seat(
            "messages",
            "errors",
            "Rewrite the error messages",
            &["edit"],
            &["lexer"],
            &["src/parser/error.rs"],
            "cargo test parser",
        ),
        seat(
            "fixtures",
            "fixtures",
            "Write a golden file per failure",
            &["edit", "bash"],
            &["auditor"],
            &["tests/fixtures"],
            "",
        ),
        seat(
            "verifier",
            "fixtures",
            "Run the fixtures against the new parser",
            &["bash"],
            &["fixtures", "messages"],
            &[],
            "",
        ),
        seat(
            "notes",
            "docs",
            "Write the changelog entry and the note for the next maintainer",
            &["edit"],
            if replanned { &["spans"] } else { &["verifier"] },
            &["docs/errors.md"],
            "",
        ),
    ];
    if replanned {
        seats.push(seat(
            "spans",
            "errors",
            "Fix the off-by-one in multi-byte spans",
            &["edit"],
            &["messages"],
            &["src/parser/render.rs"],
            "cargo test --test fixtures",
        ));
    }
    seats
}

fn offer(picks: &[(&str, &str, &str)]) -> Event {
    Event::Offer(Offer {
        profiles: vec![
            profile(
                "scout",
                "lab/glance-2",
                Some(&["read", "grep", "glob"]),
                "Fast and read-only. Finds things; changes nothing.",
                Some(Typical {
                    micros: 84_000,
                    seats: 23,
                }),
            ),
            profile(
                "builder",
                "lab/forge-4",
                None,
                "The steady one. One bounded change in a named folder, checked at the end.",
                Some(Typical {
                    micros: 412_000,
                    seats: 31,
                }),
            ),
            profile(
                "careful",
                "lab/ledger-3",
                None,
                "The most careful and the slowest. Use it where a miss is expensive.",
                Some(Typical {
                    micros: 718_000,
                    seats: 9,
                }),
            ),
            profile(
                "runner",
                "lab/sprint-1",
                Some(&["read", "bash"]),
                "Runs commands and reports. Cheap. Not for edits.",
                None,
            ),
        ],
        picks: picks
            .iter()
            .map(|(seat, profile, why)| {
                (
                    (*seat).to_owned(),
                    Pick {
                        profile: (*profile).to_owned(),
                        why: (*why).to_owned(),
                    },
                )
            })
            .collect(),
    })
}

fn confirm(cast: &[(&str, &str)], budget: Option<u64>) -> Event {
    Event::Confirm {
        cast: cast
            .iter()
            .map(|(seat, profile)| ((*seat).to_owned(), (*profile).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        budget,
    }
}

pub fn tape(now: Ms) -> Vec<Line> {
    let mut script = Script {
        at: 0,
        lines: Vec::new(),
    };
    let s = &mut script;
    s.say(0, "coordinator", plan(Vec::new()));
    s.meter(
        3,
        "coordinator",
        "read",
        "Reading the repository layout",
        spend(22_000, 31_000, 1_200, 0),
    );
    s.say(35, "coordinator", plan(seats(false)));
    s.meter(
        4,
        "coordinator",
        "grep",
        "Checking which files each seat can own",
        spend(55_000, 64_000, 2_900, 22_000),
    );
    s.say(
        5,
        "coordinator",
        offer(&[
            (
                "auditor",
                "scout",
                "Fast and read-only. Finds things; changes nothing.",
            ),
            ("lexer", "builder", "One bounded change in a named folder."),
            (
                "messages",
                "careful",
                "The messages are what users read; a miss here is expensive.",
            ),
            (
                "fixtures",
                "builder",
                "One bounded change in a named folder.",
            ),
            ("verifier", "runner", "Runs commands and reports. Cheap."),
            ("notes", "builder", "One bounded change in a named folder."),
        ]),
    );
    s.say(
        41,
        "user",
        confirm(
            &[
                ("auditor", "scout"),
                ("lexer", "builder"),
                ("messages", "careful"),
                ("fixtures", "builder"),
                ("verifier", "runner"),
                ("notes", "builder"),
            ],
            Some(BUDGET),
        ),
    );
    s.spawn(2, "auditor", "scout", "lab/glance-2");
    s.post(
        1,
        "coordinator",
        "auditor",
        "You are the auditor. Read `src/parser/` and list every way a parse fails today: the \
         input, the message the user sees, and what it should have said.\n\nOwn nothing; change \
         nothing. Post the list to the board when it is complete.",
    );
    s.spawn(1, "lexer", "builder", "lab/forge-4");
    s.post(
        1,
        "coordinator",
        "lexer",
        "You own `src/lexer.rs`. Every token must carry its line and column. Do not touch the \
         parser. Finish with `swarm done`; its check is `cargo test lexer`.",
    );
    s.meter(
        3,
        "coordinator",
        "bash",
        "Waiting on the auditor and the lexer",
        spend(80_000, 88_000, 3_700, 41_000),
    );
    s.note(3, "auditor", "read", "Reading src/parser/expr.rs");
    s.meter(
        1,
        "lexer",
        "read",
        "Reading src/lexer.rs",
        spend(41_000, 22_400, 1_900, 0),
    );
    s.meter(
        31,
        "auditor",
        "grep",
        "Searching for unwrap() in the parser",
        spend(44_000, 30_800, 2_600, 96_000),
    );
    s.meter(
        22,
        "lexer",
        "edit",
        "Adding Span to Token",
        spend(180_000, 96_300, 11_200, 210_000),
    );
    s.decide(
        15,
        "lexer",
        "span-shape",
        "A token's span is `{ line, col, len }`. Columns count bytes, not characters.",
    );
    s.note(25, "auditor", "bash", "Running the parser on the examples");
    s.post(
        58,
        "auditor",
        "coordinator",
        "**14 failure modes**, three shapes:\n\n- 9 say only `unexpected token`\n- 4 panic on \
         `unwrap()` and print a backtrace\n- 1 reports the wrong line after a multi-line \
         string\n\nFull list in `notes/failures.md`.",
    );
    s.done(
        3,
        "auditor",
        "14 failure modes listed in notes/failures.md",
        None,
        spend(120_000, 61_200, 7_400, 210_000),
    );
    s.spawn(5, "fixtures", "builder", "lab/forge-4");
    s.post(
        1,
        "coordinator",
        "fixtures",
        "You own `tests/fixtures/`. One input and one golden error per failure in \
         `notes/failures.md`. Do not edit `src/`.",
    );
    s.meter(
        8,
        "fixtures",
        "read",
        "Reading notes/failures.md",
        spend(30_000, 18_700, 1_400, 0),
    );
    s.meter(
        39,
        "lexer",
        "bash",
        "Running cargo test lexer",
        spend(350_000, 152_000, 18_900, 402_000),
    );
    s.post(
        36,
        "lexer",
        "coordinator",
        "[done] Tokens carry `Span { line, col, len }`. 41 lexer tests pass. One thing for the \
         messages seat: columns count bytes, not characters.",
    );
    s.done(
        2,
        "lexer",
        "Span on every token; 41 tests pass",
        passed(4_210),
        spend(540_000, 188_400, 24_100, 702_000),
    );
    s.spawn(6, "messages", "careful", "lab/ledger-3");
    s.post(
        1,
        "coordinator",
        "messages",
        "You own `src/parser/error.rs`. Rewrite the 14 messages in `notes/failures.md` so each \
         names the token, the line and what was expected. The lexer is done: spans are \
         `{ line, col, len }` and columns count bytes; say so if that breaks a message.",
    );
    s.meter(
        2,
        "coordinator",
        "read",
        "Reading the lexer's summary",
        spend(112_000, 121_000, 5_200, 77_000),
    );
    s.meter(
        10,
        "messages",
        "read",
        "Reading notes/failures.md",
        spend(60_000, 34_000, 2_100, 0),
    );
    s.meter(
        64,
        "fixtures",
        "write",
        "Writing fixtures 1 to 9",
        spend(210_000, 102_000, 15_200, 160_000),
    );
    s.meter(
        54,
        "messages",
        "edit",
        "Replacing the four unwrap() panics",
        spend(300_000, 131_000, 16_700, 220_000),
    );
    s.meter(
        95,
        "fixtures",
        "write",
        "Writing fixtures 10 to 14",
        spend(330_000, 144_000, 20_400, 301_000),
    );
    s.post(
        40,
        "messages",
        "fixtures",
        "Heads up: message 11 now ends with a hint line (`help: close the string on line 3`). \
         Your golden file for it needs that line.",
    );
    s.post(41, "fixtures", "messages", "Got it. Golden 11 updated.");
    s.meter(
        30,
        "messages",
        "edit",
        "Adding a hint line to message 11",
        spend(520_000, 199_000, 25_900, 389_000),
    );
    s.post(
        36,
        "fixtures",
        "coordinator",
        "[done] 14 inputs and 14 golden errors under `tests/fixtures/`.",
    );
    s.done(
        2,
        "fixtures",
        "14 fixtures with golden errors",
        None,
        spend(470_000, 171_000, 22_800, 366_000),
    );
    s.meter(
        1,
        "coordinator",
        "bash",
        "Checking spend against the budget",
        spend(150_000, 160_000, 6_900, 99_000),
    );
    s.meter(
        100,
        "messages",
        "bash",
        "Running cargo test parser",
        spend(700_000, 247_000, 31_400, 468_000),
    );
    s.post(
        92,
        "messages",
        "coordinator",
        "[done] All 14 messages rewritten; no `unwrap()` left on the error path.",
    );
    s.done(
        2,
        "messages",
        "14 messages rewritten, no panics on the error path",
        passed(11_340),
        spend(880_000, 301_000, 38_200, 590_000),
    );
    s.post(
        4,
        "coordinator",
        "user",
        "The budget is spent: $2.16 of $2.00. The verifier is ready, but I will not start it \
         until you raise the limit. To what?",
    );
    s.post(18, "user", "coordinator", "Raise it to $5.00 and go on.");
    s.say(3, "user", confirm(&[], Some(RAISED)));
    s.meter(
        2,
        "coordinator",
        "bash",
        "Budget raised; starting the verifier",
        spend(168_000, 176_000, 7_500, 112_000),
    );
    s.spawn(2, "verifier", "runner", "lab/sprint-1");
    s.post(
        1,
        "coordinator",
        "verifier",
        "Run `cargo test --test fixtures` and post the result. Change nothing.",
    );
    s.meter(
        7,
        "verifier",
        "bash",
        "Running cargo test --test fixtures",
        spend(40_000, 21_000, 1_800, 0),
    );
    s.post(
        83,
        "verifier",
        "coordinator",
        "13 of 14 pass. Fixture 7 fails: the caret is one column left of the `é`.\n\n```\n  \
         |     let café = ;\n  |              ^ expected an expression\n```",
    );
    s.say(
        2,
        "verifier",
        Event::Fail {
            error: "fixture 7: caret is one column off after a multi-byte character".into(),
            usage: Some(spend(62_000, 29_000, 2_300, 0)),
        },
    );
    s.post(
        8,
        "coordinator",
        "user",
        "The verifier failed on fixture 7, so the notes seat is held: it waited for the \
         verifier. I am planning a seat for the fix and will point the notes seat at it.",
    );
    s.decide(
        10,
        "coordinator",
        "caret-unit",
        "Carets are placed by character, not by byte. The renderer converts at the last step.",
    );
    s.meter(
        6,
        "coordinator",
        "edit",
        "Replanning: a spans seat, and the notes seat waits for it",
        spend(236_000, 241_000, 9_600, 140_000),
    );
    s.say(19, "coordinator", plan(seats(true)));
    s.say(
        6,
        "coordinator",
        offer(&[(
            "spans",
            "careful",
            "The most careful and the slowest. Use it where a miss is expensive.",
        )]),
    );
    s.say(19, "user", confirm(&[("spans", "careful")], None));
    s.spawn(2, "spans", "careful", "lab/ledger-3");
    s.post(
        1,
        "coordinator",
        "spans",
        "Fixture 7 fails: the caret lands one column left after a multi-byte character. \
         Columns count bytes; the renderer needs characters. You own `src/parser/render.rs`. \
         Your check is `cargo test --test fixtures`.",
    );
    s.meter(
        9,
        "spans",
        "read",
        "Reading src/parser/render.rs",
        spend(35_000, 20_000, 1_500, 0),
    );
    s.meter(
        52,
        "spans",
        "edit",
        "Converting byte columns to character columns",
        spend(210_000, 94_000, 12_300, 150_000),
    );
    s.meter(
        88,
        "spans",
        "bash",
        "Running cargo test --test fixtures",
        spend(450_000, 171_000, 21_800, 301_000),
    );
    s.post(
        61,
        "spans",
        "coordinator",
        "[done] The renderer walks characters, not bytes. 14 of 14 fixtures pass.",
    );
    s.done(
        2,
        "spans",
        "Carets land on the right character; 14 of 14 pass",
        passed(9_870),
        spend(640_000, 226_000, 29_700, 412_000),
    );
    s.spawn(5, "notes", "builder", "lab/forge-4");
    s.post(
        1,
        "coordinator",
        "notes",
        "You own `docs/errors.md`. Write the changelog entry and a short page on how a parse \
         error is produced: which token, which line, what was expected. Do not edit `src/`.",
    );
    s.meter(
        14,
        "notes",
        "edit",
        "Writing the changelog entry",
        spend(40_000, 19_000, 2_400, 21_000),
    );
    s.post(
        45,
        "notes",
        "coordinator",
        "[done] Changelog entry and `docs/errors.md` written.",
    );
    s.done(
        2,
        "notes",
        "Changelog entry and a page on how errors are produced",
        None,
        spend(88_000, 41_000, 5_200, 52_000),
    );
    s.post(
        24,
        "coordinator",
        "user",
        "Every parse failure now names the token, the line and what was expected. 14 fixtures \
         guard it. One seat failed on the way (a caret off by one) and a seventh seat fixed it. \
         Spent $3.06 of $5.00.",
    );
    s.meter(
        1,
        "coordinator",
        "write",
        "Writing the summary",
        spend(262_000, 266_000, 11_200, 171_000),
    );
    s.say(
        5,
        "coordinator",
        Event::Close {
            outcome: "14 readable errors, 14 fixtures, all green.".into(),
        },
    );
    let last = script.lines.last().map_or(0, |line| line.t);
    let shift = now.saturating_sub(FINISHED_AGO).saturating_sub(last);
    for line in &mut script.lines {
        line.t += shift;
    }
    script.lines
}

#[cfg(test)]
mod tests {
    use swarm_tape::{Reel, Stage, Swarm};

    use super::tape;

    const NOW: u64 = 4_000_000_000_000;

    fn reel() -> Reel {
        let mut bytes = Vec::new();
        for line in tape(NOW) {
            line.write(&mut bytes);
        }
        Reel::from_bytes(&bytes)
    }

    #[test]
    fn the_whole_tape_is_accepted() {
        let reel = reel();
        assert_eq!(reel.rejected(), 0);
        assert!(matches!(reel.live(), Swarm::Closed(_)));
    }

    #[test]
    fn the_tape_shows_every_new_fact() {
        let reel = reel();
        let end = reel.live();
        assert_eq!(end.budget(), 5_000_000);
        assert_eq!(end.decisions().len(), 2);
        assert!(end.seats().filter(|seat| !seat.after().is_empty()).count() >= 2);
        assert!(end.seats().any(|seat| !seat.owns().is_empty()));
        assert!(
            end.seats()
                .any(|seat| seat.checked().is_some_and(|c| c.passed()))
        );
        let mut broke = false;
        let mut held = false;
        let mut waits = false;
        for rows in 0..=reel.len() {
            let swarm = reel.at(rows);
            broke |= swarm.broke() && swarm.seats().any(|seat| seat.stage() == Stage::Cast);
            held |= swarm.seats().any(|seat| swarm.held(seat));
            waits |= swarm
                .seats()
                .any(|seat| seat.stage().waits() && swarm.waits(seat).next().is_some());
        }
        assert!(broke && held && waits);
    }

    #[test]
    fn the_graph_puts_every_seat_after_the_seats_it_waits_for() {
        let reel = reel();
        let end = reel.live();
        let order = crate::ui::graph::order(end);
        assert_eq!(order.len(), end.seats().count());
        let place = |name: &str| order.iter().position(|seat| seat == name).unwrap();
        for seat in end.seats() {
            for before in seat.after() {
                assert!(
                    place(before) < place(seat.name()),
                    "{before} before {}",
                    seat.name()
                );
            }
        }
    }
}
