use std::collections::BTreeMap;

use swarm_tape::{Actor, Event, Goal, Line, Ms, Offer, Pick, Plan, Profile, SeatSpec, Thread};

struct Script {
    at: Ms,
    lines: Vec<Line>,
}

impl Script {
    fn say(&mut self, after_secs: Ms, by: &str, e: Event) {
        self.at += after_secs * 1000;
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
}

fn thread(id: &str, title: &str, goal: &str) -> Thread {
    Thread {
        id: id.into(),
        title: title.into(),
        goal: goal.into(),
    }
}

fn seat(name: &str, thread: &str, task: &str, needs: &[&str]) -> SeatSpec {
    SeatSpec {
        name: name.into(),
        thread: thread.into(),
        task: task.into(),
        needs: needs.iter().map(|need| (*need).to_owned()).collect(),
        after: Vec::new(),
        owns: Vec::new(),
        check: String::new(),
    }
}

fn profile(name: &str, model: &str, tools: Option<&[&str]>, about: &str) -> Profile {
    Profile {
        name: name.into(),
        model: model.into(),
        tools: tools.map(|tools| tools.iter().map(|tool| (*tool).to_owned()).collect()),
        about: about.into(),
        typical: None,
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
        ],
        seats,
    })
}

fn seats(with_fixer: bool) -> Vec<SeatSpec> {
    let mut seats = vec![
        seat(
            "auditor",
            "errors",
            "List every way the parser fails today",
            &["read", "grep"],
        ),
        seat(
            "lexer",
            "errors",
            "Carry line and column on every token",
            &["edit"],
        ),
        seat(
            "messages",
            "errors",
            "Rewrite the error messages",
            &["edit"],
        ),
        seat(
            "fixtures",
            "fixtures",
            "Write a golden file per failure",
            &["edit", "bash"],
        ),
        seat(
            "verifier",
            "fixtures",
            "Run the fixtures against the new parser",
            &["bash"],
        ),
    ];
    if with_fixer {
        seats.push(seat(
            "spans",
            "errors",
            "Fix the off-by-one in multi-byte spans",
            &["edit"],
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
            ),
            profile(
                "builder",
                "lab/forge-4",
                None,
                "The steady one. One bounded change in a named folder, checked at the end.",
            ),
            profile(
                "careful",
                "lab/ledger-3",
                None,
                "The most careful and the slowest. Use it where a miss is expensive.",
            ),
            profile(
                "runner",
                "lab/sprint-1",
                Some(&["read", "bash"]),
                "Runs commands and reports. Cheap. Not for edits.",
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

fn confirm(cast: &[(&str, &str)]) -> Event {
    Event::Confirm {
        cast: cast
            .iter()
            .map(|(seat, profile)| ((*seat).to_owned(), (*profile).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        budget: None,
    }
}

pub fn tape(now: Ms) -> Vec<Line> {
    let mut script = Script {
        at: now.saturating_sub(47 * 60 * 1000),
        lines: Vec::new(),
    };
    let s = &mut script;
    s.say(0, "coordinator", plan(Vec::new()));
    s.say(38, "coordinator", plan(seats(false)));
    s.say(
        9,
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
                "builder",
                "One bounded change in a named folder.",
            ),
            (
                "fixtures",
                "builder",
                "One bounded change in a named folder.",
            ),
            ("verifier", "runner", "Runs commands and reports. Cheap."),
        ]),
    );
    s.say(
        41,
        "user",
        confirm(&[
            ("auditor", "scout"),
            ("lexer", "builder"),
            ("messages", "careful"),
            ("fixtures", "builder"),
            ("verifier", "runner"),
        ]),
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
         parser. Post `[done]` with the diff summary when `cargo test lexer` passes.",
    );
    s.note(6, "auditor", "read", "Reading src/parser/expr.rs");
    s.note(4, "lexer", "read", "Reading src/lexer.rs");
    s.note(
        31,
        "auditor",
        "grep",
        "Searching for unwrap() in the parser",
    );
    s.note(22, "lexer", "edit", "Adding Span to Token");
    s.note(40, "auditor", "bash", "Running the parser on the examples");
    s.post(
        58,
        "auditor",
        "coordinator",
        "**14 failure modes**, three shapes:\n\n- 9 say only `unexpected token`\n- 4 panic on \
         `unwrap()` and print a backtrace\n- 1 reports the wrong line after a multi-line \
         string\n\nFull list in `notes/failures.md`.",
    );
    s.say(
        3,
        "auditor",
        Event::Done {
            summary: "14 failure modes listed in notes/failures.md".into(),
            check: None,
            usage: None,
        },
    );
    s.spawn(5, "messages", "careful", "lab/ledger-3");
    s.post(
        1,
        "coordinator",
        "messages",
        "You own `src/parser/error.rs`. Rewrite the 14 messages in `notes/failures.md` so each \
         names the token, the line and what was expected. The lexer seat is adding spans; wait \
         for its `[done]` before you rely on them.",
    );
    s.spawn(1, "fixtures", "builder", "lab/forge-4");
    s.post(
        1,
        "coordinator",
        "fixtures",
        "You own `tests/fixtures/`. One input and one golden error per failure in \
         `notes/failures.md`. Do not edit `src/`.",
    );
    s.note(8, "messages", "read", "Reading notes/failures.md");
    s.note(5, "fixtures", "read", "Reading notes/failures.md");
    s.note(47, "lexer", "bash", "Running cargo test lexer");
    s.post(
        36,
        "lexer",
        "coordinator",
        "[done] Tokens carry `Span { line, col, len }`. 41 lexer tests pass. One thing for the \
         messages seat: columns count bytes, not characters.",
    );
    s.say(
        2,
        "lexer",
        Event::Done {
            summary: "Span on every token; 41 tests pass".into(),
            check: None,
            usage: None,
        },
    );
    s.post(
        9,
        "coordinator",
        "messages",
        "The lexer is done. Spans are `{ line, col, len }` and columns count bytes; say so if \
         that breaks a message.",
    );
    s.note(12, "messages", "write", "Writing expected-token messages");
    s.note(64, "fixtures", "write", "Writing fixtures 1 to 9");
    s.note(
        118,
        "messages",
        "edit",
        "Replacing the four unwrap() panics",
    );
    s.note(95, "fixtures", "write", "Writing fixtures 10 to 14");
    s.post(
        140,
        "messages",
        "fixtures",
        "Heads up: message 11 now ends with a hint line (`help: close the string on line 3`). \
         Your golden file for it needs that line.",
    );
    s.post(41, "fixtures", "messages", "Got it. Golden 11 updated.");
    s.post(
        77,
        "fixtures",
        "coordinator",
        "[done] 14 inputs and 14 golden errors under `tests/fixtures/`.",
    );
    s.say(
        2,
        "fixtures",
        Event::Done {
            summary: "14 fixtures with golden errors".into(),
            check: None,
            usage: None,
        },
    );
    s.note(160, "messages", "bash", "Running cargo test parser");
    s.post(
        92,
        "messages",
        "coordinator",
        "[done] All 14 messages rewritten; no `unwrap()` left on the error path.",
    );
    s.say(
        2,
        "messages",
        Event::Done {
            summary: "14 messages rewritten, no panics on the error path".into(),
            check: None,
            usage: None,
        },
    );
    s.spawn(6, "verifier", "runner", "lab/sprint-1");
    s.post(
        1,
        "coordinator",
        "verifier",
        "Run `cargo test --test fixtures` and post the result. Change nothing.",
    );
    s.note(7, "verifier", "bash", "Running cargo test --test fixtures");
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
            usage: None,
        },
    );
    s.say(34, "coordinator", plan(seats(true)));
    s.say(
        6,
        "coordinator",
        offer(&[(
            "spans",
            "careful",
            "The most careful and the slowest. Use it where a miss is expensive.",
        )]),
    );
    s.say(19, "user", confirm(&[("spans", "careful")]));
    s.spawn(2, "spans", "careful", "lab/ledger-3");
    s.post(
        1,
        "coordinator",
        "spans",
        "Fixture 7 fails: the caret lands one column left after a multi-byte character. \
         Columns count bytes; the renderer needs characters. You own `src/parser/render.rs`.",
    );
    s.note(9, "spans", "read", "Reading src/parser/render.rs");
    s.note(
        52,
        "spans",
        "edit",
        "Converting byte columns to character columns",
    );
    s.note(88, "spans", "bash", "Running cargo test --test fixtures");
    s.post(
        61,
        "spans",
        "coordinator",
        "[done] The renderer walks characters, not bytes. 14 of 14 fixtures pass.",
    );
    s.say(
        2,
        "spans",
        Event::Done {
            summary: "Carets land on the right character; 14 of 14 pass".into(),
            check: None,
            usage: None,
        },
    );
    s.post(
        24,
        "coordinator",
        "user",
        "Every parse failure now names the token, the line and what was expected. 14 fixtures \
         guard it. One seat failed on the way (a caret off by one) and a sixth seat fixed it.",
    );
    s.say(
        5,
        "coordinator",
        Event::Close {
            outcome: "14 readable errors, 14 fixtures, all green.".into(),
        },
    );
    script.lines
}
