use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const PLAN: &str = r#"{"goal":{"title":"Check the command line"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one"},{"name":"s2","thread":"t","task":"two"}]}"#;
const PROFILES: &str =
    r#""profiles":[{"name":"old","tools":["read"]},{"name":"new","tools":["read"]}]"#;
const ONLY_NEW: &str = r#""profiles":[{"name":"new","tools":["read"]}]"#;
const CHECKED: &str = r#"{"goal":{"title":"Prove the work"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one","check":"echo ran for $SWARM_SEAT; test -f proof"},
          {"name":"s2","thread":"t","task":"two"}]}"#;
const SLOW: &str = r#"{"goal":{"title":"Kill the slow check"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one","check":"touch started; (sleep 2; touch late) & wait"}]}"#;
const ORDERED: &str = r#"{"goal":{"title":"Run in order"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one"},
          {"name":"s2","thread":"t","task":"two","after":["s1"]},
          {"name":"s3","thread":"t","task":"three","after":["s1","s2"]}]}"#;
const OWNED: &str = r#"{"goal":{"title":"Own the files"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"a","thread":"t","task":"first","owns":["src/a.rs"],"check":"true"},
          {"name":"b","thread":"t","task":"second","after":["a"],"owns":["src/b.rs"]},
          {"name":"c","thread":"t","task":"third"}]}"#;
const THREE: &str = r#"{"goal":{"title":"Cost three seats"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one"},{"name":"s2","thread":"t","task":"two"},
          {"name":"s3","thread":"t","task":"three"},{"name":"s4","thread":"t","task":"four"}]}"#;
const REJECTED: i32 = 2;
const TIMED_OUT: i32 = 3;
const SETTLE_MS: u64 = 300;
const CHECK_FAILED: i32 = 4;
const SIGTERM: i32 = 15;
const HANG: Duration = Duration::from_secs(4);
const AGENT_MARKS: [&str; 7] = [
    "AGENT",
    "AI_AGENT",
    "CLAUDECODE",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "OPENCODE",
];

struct Bench {
    home: PathBuf,
    cwd: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("swarm-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (home, cwd) = (root.join("home"), root.join("work"));
        std::fs::create_dir_all(&cwd).expect("scratch");
        Self { home, cwd }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_swarm"));
        command
            .args(args)
            .current_dir(&self.cwd)
            .env("SWARM_HOME", &self.home)
            .env("HOME", &self.home)
            .env_remove("SWARM_TAPE");
        for mark in AGENT_MARKS {
            command.env_remove(mark);
        }
        command
    }

    fn run(&self, args: &[&str], input: &str) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("swarm");
        std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), input.as_bytes())
            .expect("write stdin");
        child.wait_with_output().expect("output")
    }

    fn ok(&self, args: &[&str], input: &str) -> String {
        let out = self.run(args, input);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn code(&self, args: &[&str]) -> i32 {
        self.run(args, "").status.code().expect("exit code")
    }

    fn opened(&self) -> PathBuf {
        PathBuf::from(self.ok(&["plan", "--new"], PLAN).trim())
    }

    fn open(&self, plan: &str) -> PathBuf {
        PathBuf::from(self.ok(&["plan", "--new"], plan).trim())
    }

    fn cast(&self, plan: &str, seats: &[&str]) {
        self.open(plan);
        let picks: Vec<String> = seats
            .iter()
            .map(|seat| format!(r#""{seat}":{{"profile":"old"}}"#))
            .collect();
        self.ok(
            &["offer"],
            &format!(r#"{{{PROFILES},"picks":{{{}}}}}"#, picks.join(",")),
        );
        self.ok(&["confirm", "--all"], "");
    }

    fn tape(&self) -> String {
        std::fs::read_to_string(self.ok(&["path"], "").trim()).expect("tape")
    }

    fn stderr(&self, args: &[&str]) -> (i32, String) {
        let out = self.run(args, "");
        (
            out.status.code().expect("exit code"),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn status(&self) -> serde_json::Value {
        serde_json::from_str(&self.ok(&["status", "--json"], "")).expect("status json")
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_tape_is_private_and_only_plan_creates_one() {
    let bench = Bench::new("private");
    assert_ne!(bench.code(&["note", "s1", "hello"]), 0);
    let stray = bench.cwd.join("typo.jsonl");
    assert_ne!(
        bench.code(&[
            "note",
            "s1",
            "hello",
            "--tape",
            stray.to_str().expect("path")
        ]),
        0
    );
    assert!(!stray.exists());
    let tape = bench.opened();
    assert_eq!(mode(&tape), 0o600);
    assert_eq!(mode(tape.parent().expect("dir")), 0o700);
}

#[test]
fn wait_knows_what_it_waits_for_and_notices_a_close() {
    let bench = Bench::new("wait");
    bench.opened();
    assert_eq!(
        bench.code(&["wait", "--for", "settle", "--timeout", "1"]),
        1
    );
    assert_eq!(bench.code(&["wait", "--for", "cast", "--timeout", "0"]), 3);
    bench.ok(&["close", "enough"], "");
    assert_eq!(
        bench.code(&["wait", "--for", "cast", "--timeout", "1"]),
        REJECTED
    );
    assert_eq!(
        bench.code(&["wait", "--for", "closed", "--timeout", "1"]),
        0
    );
}

#[test]
fn a_body_is_read_from_stdin_only_when_asked() {
    let bench = Bench::new("body");
    bench.opened();
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}}}}}}"#),
    );
    bench.ok(&["confirm", "s1=old"], "");
    bench.ok(&["spawn", "s1", "old"], "");
    let started = Instant::now();
    let mut held = Command::new("sleep")
        .arg(HANG.as_secs().to_string())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sleep");
    let out = bench
        .command(&[
            "post",
            "s1",
            "coordinator",
            "hello",
            "--",
            "--not",
            "a",
            "flag",
        ])
        .stdin(held.stdout.take().expect("pipe"))
        .output()
        .expect("post");
    assert!(out.status.success());
    assert!(
        started.elapsed() < HANG,
        "post waited for a pipe that never closed"
    );
    let _ = held.kill();
    let _ = held.wait();
    bench.ok(&["done", "s1", "-"], "from stdin\n");
    let tape = std::fs::read_to_string(bench.ok(&["path"], "").trim()).expect("tape");
    assert!(tape.contains(r#""body":"hello --not a flag""#), "{tape}");
    assert!(tape.contains(r#""summary":"from stdin""#), "{tape}");
}

#[test]
fn confirm_all_skips_a_pick_that_is_no_longer_on_offer() {
    let bench = Bench::new("stale");
    bench.opened();
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}},"s2":{{"profile":"old"}}}}}}"#),
    );
    bench.ok(
        &["offer"],
        &format!(r#"{{{ONLY_NEW},"picks":{{"s2":{{"profile":"new"}}}}}}"#),
    );
    assert_eq!(bench.status()["phase"], "planning");
    bench.ok(&["confirm", "--all"], "");
    let status = bench.status();
    assert_eq!(status["seats"][0]["stage"], "planned");
    assert_eq!(status["seats"][1]["profile"], "new");
}

#[test]
fn a_swarm_closed_after_only_failures_is_not_open() {
    let bench = Bench::new("closed");
    bench.opened();
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}}}}}}"#),
    );
    bench.ok(&["confirm", "s1=old"], "");
    bench.ok(&["spawn", "s1", "old"], "");
    assert_eq!(bench.status()["open"], true);
    bench.ok(&["fail", "s1", "boom"], "");
    bench.ok(&["close"], "");
    let status = bench.status();
    assert_eq!(status["phase"], "error");
    assert_eq!(status["open"], false);
    assert_eq!(bench.code(&["spawn", "s2", "old"]), REJECTED);
}

#[test]
fn the_task_opens_the_tape_and_its_plan_fills_that_tape() {
    let bench = Bench::new("ask");
    let asked = PathBuf::from(
        bench
            .ok(
                &["plan", "--new", "--goal", "Check the command line by hand"],
                "",
            )
            .trim(),
    );
    let status = bench.status();
    assert_eq!(status["phase"], "planning");
    assert_eq!(status["goal"]["title"], "Check the command line by hand");
    assert_eq!(bench.opened(), asked);
    let status = bench.status();
    assert_eq!(status["goal"]["title"], "Check the command line");
    assert_eq!(status["tally"]["seats"], 2);
    assert_eq!(bench.code(&["plan", "--goal", "Only a new title"]), 1);
    assert_eq!(bench.status()["tally"]["seats"], 2);
    assert_ne!(bench.opened(), asked);
}

#[test]
fn an_agents_shell_cannot_confirm_the_cast() {
    let bench = Bench::new("agent");
    bench.opened();
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}}}}}}"#),
    );
    for mark in AGENT_MARKS {
        let refused = bench
            .command(&["confirm", "--all"])
            .env(mark, "1")
            .stdin(Stdio::null())
            .output()
            .expect("swarm");
        assert_eq!(refused.status.code(), Some(REJECTED), "{mark}");
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains(mark),
            "{mark}"
        );
    }
    assert_eq!(bench.status()["seats"][0]["stage"], "planned");
    bench.ok(&["confirm", "--all"], "");
    assert_eq!(bench.status()["seats"][0]["stage"], "cast");
}

#[test]
fn a_failing_check_keeps_the_seat_live_and_a_passing_one_ends_it() {
    let bench = Bench::new("check");
    bench.cast(CHECKED, &["s1", "s2"]);
    bench.ok(&["spawn", "s1", "old"], "");
    let refused = bench.run(&["done", "s1", "all good"], "");
    assert_eq!(refused.status.code(), Some(CHECK_FAILED));
    assert!(String::from_utf8_lossy(&refused.stdout).contains("ran for s1"));
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("check failed (exit 1)"), "{message}");
    assert!(message.contains("ran for s1"), "{message}");
    assert_eq!(bench.status()["seats"][0]["stage"], "working");
    assert!(!bench.tape().contains(r#""e":{"done""#));
    let (code, message) = bench.stderr(&["check", "s1"]);
    assert_eq!(code, CHECK_FAILED, "{message}");
    let tape = bench.tape();
    assert!(
        tape.contains(r#""text":"check failed (exit 1) in "#),
        "{tape}"
    );
    assert!(tape.contains(r#""tool":"check""#), "{tape}");

    std::fs::write(bench.cwd.join("proof"), "").expect("proof");
    assert!(bench.ok(&["check", "s1"], "").contains("check passed in"));
    bench.ok(
        &["done", "s1", "all good", "--usage", r#"{"micros":12000}"#],
        "",
    );
    let status = bench.status();
    assert_eq!(status["seats"][0]["stage"], "done");
    assert_eq!(status["seats"][0]["checked"]["exit"], 0);
    assert_eq!(
        status["seats"][0]["check"],
        "echo ran for $SWARM_SEAT; test -f proof"
    );
    assert_eq!(status["seats"][0]["usage"]["micros"], 12000);
    assert_eq!(status["seats"][1]["checked"], serde_json::Value::Null);
    let tape = bench.tape();
    assert!(tape.contains(r#""summary":"all good""#), "{tape}");
    assert!(tape.contains(r#""check":{"exit":0"#), "{tape}");
    let text = bench.ok(&["status"], "");
    assert!(text.contains("spent $0.01"), "{text}");
    let row = text
        .lines()
        .find(|line| line.contains(" s1 "))
        .expect("s1 row");
    assert!(row.ends_with("check passed · $0.01"), "{row}");

    let out = bench.ok(&["check", "s2"], "");
    assert!(out.contains("s2 has no check"), "{out}");
    assert_eq!(bench.code(&["check", "nobody"]), 1);
}

#[test]
fn a_check_that_runs_too_long_is_killed_with_everything_it_started() {
    let bench = Bench::new("slow");
    bench.cast(SLOW, &["s1"]);
    bench.ok(&["spawn", "s1", "old"], "");
    let started = Instant::now();
    let (code, message) = bench.stderr(&["done", "s1", "finished", "--timeout", "1"]);
    assert_eq!(code, CHECK_FAILED, "{message}");
    assert!(message.contains("check failed (exit 124)"), "{message}");
    assert!(started.elapsed() < HANG, "the check was not stopped");
    assert_eq!(bench.status()["seats"][0]["stage"], "working");
    let (code, message) = bench.stderr(&["check", "s1", "--timeout", "1"]);
    assert_eq!(code, CHECK_FAILED, "{message}");
    assert!(message.contains("exit 124"), "{message}");
    std::thread::sleep(Duration::from_secs(3));
    assert!(
        !bench.cwd.join("late").exists(),
        "a child outlived its check"
    );
    assert_eq!(bench.code(&["check", "s1", "--timeout", "soon"]), 1);
}

#[test]
fn a_signal_to_swarm_stops_the_check_it_is_running() {
    let bench = Bench::new("signal");
    bench.cast(SLOW, &["s1"]);
    bench.ok(&["spawn", "s1", "old"], "");
    let mut running = bench
        .command(&["check", "s1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("check");
    let until = Instant::now() + HANG;
    while !bench.cwd.join("started").exists() {
        assert!(Instant::now() < until, "the check never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    let sent = Command::new("kill")
        .args(["-TERM", &running.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    assert_eq!(running.wait().expect("exit").signal(), Some(SIGTERM));
    std::thread::sleep(Duration::from_secs(3));
    assert!(!bench.cwd.join("late").exists(), "a child outlived swarm");
}

#[test]
fn usage_and_budget_reach_the_tape() {
    let bench = Bench::new("usage");
    bench.open(PLAN);
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}},"s2":{{"profile":"old"}}}}}}"#),
    );
    bench.ok(&["confirm", "s1=old", "--budget", "2.50"], "");
    assert_eq!(bench.status()["budget"], 2_500_000);
    assert_eq!(bench.status()["seats"][1]["stage"], "planned");
    bench.ok(&["confirm", "--budget", "3"], "");
    assert_eq!(bench.status()["budget"], 3_000_000);
    assert_eq!(bench.status()["seats"][1]["stage"], "planned");
    bench.ok(&["confirm", "--all", "--budget", "4.000001"], "");
    assert_eq!(bench.status()["budget"], 4_000_001);
    assert_eq!(bench.status()["seats"][1]["stage"], "cast");

    bench.ok(&["spawn", "s1", "old"], "");
    bench.ok(&["spawn", "s2", "old"], "");
    bench.ok(
        &[
            "note",
            "s1",
            "reading",
            "--usage",
            r#"{"input":1200,"output":300,"micros":4100}"#,
        ],
        "",
    );
    bench.ok(
        &[
            "note",
            "coordinator",
            "planning",
            "--usage",
            r#"{"micros":900}"#,
        ],
        "",
    );
    let status = bench.status();
    assert_eq!(status["seats"][0]["usage"]["input"], 1200);
    assert_eq!(status["seats"][0]["usage"]["output"], 300);
    assert_eq!(status["seats"][0]["usage"]["micros"], 4100);
    assert_eq!(status["lead"]["micros"], 900);
    assert_eq!(status["spent"], 5000);
    bench.ok(
        &["done", "s1", "-", "--usage", r#"{"micros":9000}"#],
        "text",
    );
    bench.ok(&["fail", "s2", "boom", "--usage", r#"{"output":7}"#], "");
    let status = bench.status();
    assert_eq!(status["seats"][0]["usage"]["micros"], 9000);
    assert_eq!(status["seats"][1]["usage"]["output"], 7);
    assert_eq!(status["spent"], 9900);
    bench.ok(&["confirm", "--budget", "0"], "");
    assert_eq!(bench.status()["budget"], 0);

    let (code, message) = bench.stderr(&["note", "s1", "again", "--usage", "lots"]);
    assert_eq!(code, 1);
    assert!(message.contains("micros"), "{message}");
    let (code, message) = bench.stderr(&["fail", "s1", "again", "--usage", r#"{"cost":1}"#]);
    assert_eq!(code, 1);
    assert!(message.contains("cost"), "{message}");
    for budget in ["lots", "1.2.3", "-1", "0.0000001", ""] {
        let (code, message) = bench.stderr(&["confirm", "--budget", budget]);
        assert_eq!(code, 1, "{budget}: {message}");
        assert!(message.contains("--budget"), "{message}");
    }
    assert_eq!(bench.status()["budget"], 0);
}

#[test]
fn a_spawn_past_the_budget_is_refused_until_the_user_raises_it() {
    let bench = Bench::new("budget");
    bench.cast(PLAN, &["s1", "s2"]);
    bench.ok(&["wait", "--for", "budget", "--timeout", "1"], "");
    bench.ok(&["confirm", "--budget", "0.01"], "");
    bench.ok(&["spawn", "s1", "old"], "");
    bench.ok(
        &["note", "s1", "working", "--usage", r#"{"micros":20000}"#],
        "",
    );
    let (code, message) = bench.stderr(&["spawn", "s2", "old"]);
    assert_eq!(code, REJECTED);
    assert!(
        message.contains("spent $0.02 of the $0.01 budget"),
        "{message}"
    );
    assert_eq!(bench.status()["broke"], true);
    assert_eq!(
        bench.code(&["wait", "--for", "budget", "--timeout", "0"]),
        3
    );
    bench.ok(&["done", "s1", "stopped early"], "");
    let status = bench.status();
    assert_eq!(status["phase"], "stalled");
    let text = bench.ok(&["status"], "");
    assert!(
        text.contains("Budget reached: $0.02 of $0.01; 1 seat waits to start"),
        "{text}"
    );

    let mut waiting = bench
        .command(&["wait", "--for", "budget", "--timeout", "20"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("wait");
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        waiting.try_wait().expect("poll").is_none(),
        "wait returned while the swarm was broke"
    );
    bench.ok(&["confirm", "--budget", "1.00"], "");
    let out = waiting.wait_with_output().expect("wait output");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("s2\told"));
    bench.ok(&["spawn", "s2", "old"], "");
    assert_eq!(bench.status()["broke"], false);
}

#[test]
fn a_spawn_that_waits_names_what_it_waits_for() {
    let bench = Bench::new("waits");
    bench.cast(ORDERED, &["s1", "s2", "s3"]);
    let (code, message) = bench.stderr(&["spawn", "s3", "old"]);
    assert_eq!(code, REJECTED);
    assert!(
        message.contains("s3 still waits for: s1 (cast), s2 (cast)"),
        "{message}"
    );
    let status = bench.status();
    assert_eq!(status["seats"][2]["after"], serde_json::json!(["s1", "s2"]));
    assert_eq!(status["seats"][2]["waits"], serde_json::json!(["s1", "s2"]));
    assert_eq!(status["seats"][0]["ready"], true);
    assert_eq!(status["seats"][1]["ready"], false);
    bench.ok(&["spawn", "s1", "old"], "");
    let (_, message) = bench.stderr(&["spawn", "s2", "old"]);
    assert!(
        message.contains("s2 still waits for: s1 (spawning)"),
        "{message}"
    );
    let text = bench.ok(&["status"], "");
    let row = text
        .lines()
        .find(|line| line.contains(" s2 "))
        .expect("s2 row");
    assert!(row.ends_with("waits for s1 (spawning)"), "{row}");

    bench.ok(&["fail", "s1", "boom"], "");
    let (code, message) = bench.stderr(&["spawn", "s2", "old"]);
    assert_eq!(code, REJECTED);
    assert!(message.contains("s2 waits for: s1 (failed)"), "{message}");
    assert!(
        message.contains("s1 (failed) ended without finishing, so s2 cannot start"),
        "{message}"
    );
    let status = bench.status();
    assert_eq!(status["phase"], "error");
    assert_eq!(status["seats"][1]["held"], true);
    assert_eq!(status["seats"][1]["ready"], false);
    let text = bench.ok(&["status"], "");
    assert!(
        text.contains("2 seats wait for a seat that did not finish"),
        "{text}"
    );
    let row = text
        .lines()
        .find(|line| line.contains(" s3 "))
        .expect("s3 row");
    assert!(row.ends_with("held: s1 (failed) did not finish"), "{row}");
}

#[test]
fn decisions_are_recorded_and_read_back() {
    let bench = Bench::new("decisions");
    bench.cast(PLAN, &["s1"]);
    bench.ok(&["spawn", "s1", "old"], "");
    assert_eq!(bench.ok(&["decisions"], ""), "");
    bench.ok(
        &["decide", "coordinator", "span", "Tokens carry a span."],
        "",
    );
    bench.ok(
        &["decide", "s1", "errors", "-"],
        "All errors end\nwith a hint.\n",
    );
    assert_eq!(bench.code(&["decide", "s2", "x", "not live"]), REJECTED);
    assert_eq!(
        bench.code(&["decide", "coordinator", "two words", "text"]),
        REJECTED
    );
    assert_eq!(
        bench.code(&["decide", "coordinator", "blank", "  "]),
        REJECTED
    );
    assert_eq!(bench.code(&["decide", "coordinator", "span"]), REJECTED);
    bench.ok(
        &["decide", "user", "span", "Tokens carry a span of bytes."],
        "",
    );
    assert_eq!(
        bench.ok(&["decisions"], ""),
        "span    user  Tokens carry a span of bytes.\nerrors  s1    All errors end with a hint.\n"
    );
    let wanted = serde_json::json!([
        {"key": "span", "by": "user", "text": "Tokens carry a span of bytes."},
        {"key": "errors", "by": "s1", "text": "All errors end\nwith a hint."},
    ]);
    let listed: serde_json::Value =
        serde_json::from_str(&bench.ok(&["decisions", "--json"], "")).expect("json");
    assert_eq!(listed, wanted);
    assert_eq!(bench.status()["decisions"], wanted);
}

#[test]
fn a_brief_holds_only_what_applies() {
    let bench = Bench::new("brief");
    bench.cast(PLAN, &["s1"]);
    assert_eq!(
        bench.ok(&["brief", "s1"], ""),
        "## Decisions\n\nRecord a decision other seats need with `swarm decide s1 KEY \"TEXT\"`. Read them all with `swarm decisions`.\n"
    );
    assert_eq!(bench.code(&["brief", "nobody"]), 1);

    let bench = Bench::new("brief-owned");
    bench.cast(OWNED, &["a", "b", "c"]);
    let first = bench.ok(&["brief", "a"], "");
    assert!(
        first.contains("You own these paths. Edit nothing else:\n\n- `src/a.rs`\n"),
        "{first}"
    );
    assert!(first.contains("- `src/b.rs` (b)"), "{first}");
    assert!(first.contains("`swarm check a`"), "{first}");
    assert!(first.contains("```sh\ntrue\n```"), "{first}");
    assert!(!first.contains("before you reported"), "{first}");

    let third = bench.ok(&["brief", "c"], "");
    assert!(!third.contains("You own"), "{third}");
    assert!(!third.contains("## Check"), "{third}");
    assert!(
        third.contains("- `src/a.rs` (a)\n- `src/b.rs` (b)\n"),
        "{third}"
    );

    let second = bench.ok(&["brief", "b"], "");
    assert!(!second.contains("before you reported"), "{second}");
    assert!(second.contains("- `src/a.rs` (a)"), "{second}");
    assert!(!second.contains("## Check"), "{second}");

    bench.ok(&["spawn", "a", "old"], "");
    bench.ok(
        &["decide", "coordinator", "span", "Tokens carry a span."],
        "",
    );
    bench.ok(&["done", "a", "wrote it"], "");
    let second = bench.ok(&["brief", "b"], "");
    assert!(
        second.contains("## What the seats before you reported\n\n- `a`: wrote it\n"),
        "{second}"
    );
    assert!(!second.contains("src/a.rs"), "{second}");
    assert!(
        second.contains("- `span` (coordinator): Tokens carry a span.\n\nRecord a decision"),
        "{second}"
    );
}

#[test]
fn resume_hands_over_an_open_swarm() {
    let bench = Bench::new("resume");
    let (code, message) = bench.stderr(&["resume"]);
    assert_eq!(code, REJECTED);
    assert!(message.contains("no swarm is open"), "{message}");

    bench.open(CHECKED);
    bench.ok(
        &["offer"],
        &format!(r#"{{{PROFILES},"picks":{{"s1":{{"profile":"old"}}}}}}"#),
    );
    bench.ok(&["confirm", "s1=old"], "");
    bench.ok(&["spawn", "s1", "old", "vendor/model"], "");
    bench.ok(
        &[
            "note",
            "s1",
            "reading the lexer",
            "--usage",
            r#"{"micros":130000}"#,
        ],
        "",
    );
    bench.ok(
        &[
            "note",
            "coordinator",
            "planning",
            "--usage",
            r#"{"input":2000,"micros":20000}"#,
        ],
        "",
    );
    bench.ok(
        &["decide", "coordinator", "span", "Tokens carry a span."],
        "",
    );
    for number in 1..=12 {
        let body = format!("post-{number:02}\nsecond line");
        bench.ok(&["post", "coordinator", "s1", &body], "");
    }
    bench.ok(&["confirm", "--budget", "0.10"], "");
    let page = bench.ok(&["resume"], "");
    for wanted in [
        "# Prove the work\n",
        "State: ",
        "2 seats: 1 planned, 1 working",
        "spent $0.15 of $0.10",
        "The coordinator has used $0.02 and 2.0k tokens so far.",
        "- `t` moving, 0/2 done, $0.13: One thread",
        "- `s1` in `t`: working on `old` (vendor/model)\n",
        "  - task: one\n",
        "  - check: `echo ran for $SWARM_SEAT; test -f proof`\n",
        "  - doing: reading the lexer\n",
        "  - cost: $0.13\n",
        "- `s2` in `t`: planned\n",
        "- To confirm a profile: `s2` (not offered yet: run `swarm offer`).",
        "- The budget is spent: $0.15 of $0.10.",
        "## Ready to start now\n\nNo seat.\n",
        "- `span` (coordinator): Tokens carry a span.\n",
        "- coordinator → s1: post-12\n",
        "- coordinator → s1: post-03\n",
        "A seat runs once.",
        "Only the user confirms",
        "A spawn is a claim.",
    ] {
        assert!(page.contains(wanted), "{wanted}\n{page}");
    }
    for unwanted in ["post-02", "post-01", "second line"] {
        assert!(!page.contains(unwanted), "{unwanted}\n{page}");
    }

    bench.ok(&["confirm", "s2=old", "--budget", "5"], "");
    let page = bench.ok(&["resume"], "");
    assert!(
        page.contains("`s2` on `old`. Start each on exactly its profile."),
        "{page}"
    );
    assert!(
        page.contains("## Waiting for the user\n\nNothing.\n"),
        "{page}"
    );

    bench.ok(&["close", "enough"], "");
    let (code, message) = bench.stderr(&["resume"]);
    assert_eq!(code, REJECTED);
    assert!(message.contains("closed"), "{message}");
}

#[test]
fn offer_fills_typical_from_the_past_tapes_of_this_machine() {
    let bench = Bench::new("typical");
    bench.cast(THREE, &["s1", "s2", "s3", "s4"]);
    for seat in ["s1", "s2", "s3"] {
        bench.ok(&["spawn", seat, "old"], "");
    }
    bench.ok(&["done", "s1", "x", "--usage", r#"{"micros":3000}"#], "");
    bench.ok(&["done", "s2", "x", "--usage", r#"{"micros":5000}"#], "");
    bench.ok(&["done", "s3", "x"], "");
    bench.ok(&["cancel", "s4", "not needed"], "");
    bench.ok(&["close"], "");
    let tapes = bench.home.join("tapes");
    std::fs::write(
        tapes.join("junk.jsonl"),
        b"\xff\x00{\"t\": nope\n{\"t\":1}\n",
    )
    .expect("junk");
    std::fs::write(
        tapes.join("empty.jsonl"),
        r#"{"t":1,"by":"coordinator","e":{"close":{}}}"#,
    )
    .expect("empty");

    bench.open(PLAN);
    let input = r#"{"profiles":[{"name":"old","tools":["read"]},
        {"name":"new","tools":["read"],"typical":{"micros":1,"seats":9}},
        {"name":"fresh","tools":["read"]}],
        "picks":{"s1":{"profile":"old"}}}"#;
    bench.ok(&["offer"], input);
    let profiles = bench.status()["profiles"].clone();
    assert_eq!(
        profiles[0]["typical"],
        serde_json::json!({"micros": 4000, "seats": 2})
    );
    assert_eq!(
        profiles[1]["typical"],
        serde_json::json!({"micros": 1, "seats": 9})
    );
    assert_eq!(profiles[2].get("typical"), None);
}

#[test]
fn help_lists_the_new_commands_and_the_check_exit() {
    let bench = Bench::new("help");
    let help = bench.ok(&["help"], "");
    for wanted in [
        "swarm check SEAT",
        "swarm decide FROM KEY TEXT | -",
        "swarm decisions [--json]",
        "swarm brief SEAT",
        "swarm resume",
        "cast|settled|closed|budget",
        "--usage JSON",
        "--budget USD",
        "4 the seat's check failed",
    ] {
        assert!(help.contains(wanted), "{wanted}\n{help}");
    }
}

#[test]
fn a_jailed_shell_hands_its_line_to_the_broker() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    let bench = Bench::new("broker");
    bench.cast(PLAN, &["s1", "s2"]);
    bench.ok(&["spawn", "s1", "old"], "");
    let tape = PathBuf::from(bench.ok(&["path"], "").trim())
        .canonicalize()
        .expect("tape");
    let socket = bench.cwd.join("s1.sock");
    let listener = UnixListener::bind(&socket).expect("socket");
    let served = tape.clone();
    let broker = std::thread::spawn(move || {
        let mut asked = Vec::new();
        for stream in listener.incoming().take(2) {
            let mut stream = stream.expect("stream");
            let mut ask = String::new();
            BufReader::new(&stream).read_line(&mut ask).expect("ask");
            let ask: serde_json::Value = serde_json::from_str(&ask).expect("json");
            let reply = if ask["line"]["by"] == "s1" {
                let mut file = std::fs::OpenOptions::new()
                    .append(true)
                    .open(&served)
                    .expect("tape");
                writeln!(file, "{}", ask["line"]).expect("append");
                let end = file.metadata().expect("size").len();
                format!("{{\"ok\":true,\"end\":{end}}}\n")
            } else {
                "{\"ok\":false,\"error\":\"this socket writes as s1 only\"}\n".to_owned()
            };
            stream.write_all(reply.as_bytes()).expect("reply");
            asked.push(ask["tape"].as_str().map(PathBuf::from));
        }
        asked
    });
    let jailed = |args: &[&str]| {
        bench
            .command(args)
            .env("SWARM_BROKER", &socket)
            .output()
            .expect("swarm")
    };
    let said = jailed(&["post", "s1", "coordinator", "Halfway."]);
    assert!(
        said.status.success(),
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
    let forged = jailed(&["post", "coordinator", "s1", "Stop."]);
    assert_eq!(forged.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&forged.stderr).contains("writes as s1 only"));
    assert_eq!(
        broker.join().expect("broker"),
        [Some(tape.clone()), Some(tape)]
    );
    assert_eq!(bench.status()["posts"], 1);
    assert_eq!(bench.status()["seats"][0]["stage"], "working");
}

#[test]
fn wait_for_ready_returns_when_a_seat_can_start_and_gives_up_when_it_never_will() {
    let bench = Bench::new("ready");
    bench.cast(ORDERED, &["s1", "s2", "s3"]);
    assert_eq!(bench.code(&["wait", "--for", "ready"]), 1);
    assert_eq!(
        bench.code(&["wait", "--for", "ready", "s2", "--timeout", "0"]),
        TIMED_OUT
    );
    assert_eq!(bench.code(&["wait", "--for", "ready", "s1"]), 0);
    bench.ok(&["spawn", "s1", "old"], "");
    let (code, message) = bench.stderr(&["wait", "--for", "ready", "s1"]);
    assert_eq!(code, REJECTED);
    assert!(message.contains("`s1` has already started"), "{message}");
    let started = Instant::now();
    let mut waiter = bench
        .command(&["wait", "--for", "ready", "s2"])
        .stdout(Stdio::null())
        .spawn()
        .expect("swarm");
    std::thread::sleep(Duration::from_millis(SETTLE_MS));
    assert!(waiter.try_wait().expect("poll").is_none());
    bench.ok(&["done", "s1", "ok"], "");
    assert!(waiter.wait().expect("wait").success());
    assert!(started.elapsed() < HANG);
    bench.ok(&["spawn", "s2", "old"], "");
    bench.ok(&["fail", "s2", "broke"], "");
    let (code, message) = bench.stderr(&["wait", "--for", "ready", "s3"]);
    assert_eq!(code, REJECTED);
    assert!(
        message.contains("s2 (failed) ended without finishing, so `s3` cannot start"),
        "{message}"
    );
    let (code, message) = bench.stderr(&["wait", "--for", "ready", "ghost"]);
    assert_eq!(code, REJECTED);
    assert!(message.contains("no seat `ghost`"), "{message}");
}

#[test]
fn a_plan_the_fold_rejects_opens_no_tape() {
    let bench = Bench::new("misfit");
    let looped = r#"{"goal":{"title":"Wait in a circle"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"a","thread":"t","task":"one","after":["b"]},
          {"name":"b","thread":"t","task":"two","after":["a"]}]}"#;
    let out = bench.run(&["plan", "--new"], looped);
    assert_eq!(out.status.code(), Some(REJECTED));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("wait for each other in a circle"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!bench.home.join("tapes").exists());
    assert_eq!(bench.code(&["path"]), 1);
}

#[test]
fn a_broker_that_misreports_the_position_is_an_error_not_a_crash() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    let bench = Bench::new("liar");
    bench.cast(PLAN, &["s1", "s2"]);
    bench.ok(&["spawn", "s1", "old"], "");
    let socket = bench.cwd.join("s1.sock");
    let listener = UnixListener::bind(&socket).expect("socket");
    let broker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("stream");
        let mut ask = String::new();
        BufReader::new(&stream).read_line(&mut ask).expect("ask");
        let reply = format!("{{\"ok\":true,\"end\":{}}}\n", u64::MAX);
        stream.write_all(reply.as_bytes()).expect("reply");
    });
    let out = bench
        .command(&["post", "s1", "coordinator", "Halfway."])
        .env("SWARM_BROKER", &socket)
        .output()
        .expect("swarm");
    broker.join().expect("broker");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("shorter than the position"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(bench.status()["posts"], 0);
}
