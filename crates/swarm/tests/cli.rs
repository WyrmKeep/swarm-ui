use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const PLAN: &str = r#"{"goal":{"title":"Check the command line"},
 "threads":[{"id":"t","title":"One thread"}],
 "seats":[{"name":"s1","thread":"t","task":"one"},{"name":"s2","thread":"t","task":"two"}]}"#;
const PROFILES: &str =
    r#""profiles":[{"name":"old","tools":["read"]},{"name":"new","tools":["read"]}]"#;
const ONLY_NEW: &str = r#""profiles":[{"name":"new","tools":["read"]}]"#;
const REJECTED: i32 = 2;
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
