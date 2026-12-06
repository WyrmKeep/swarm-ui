use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use swarm_tape::chaos::{Chaos, Rng};
use swarm_tape::{Line, Reel, Row, Swarm};

use crate::store::Follow;
use crate::ui;

const SPAWNS: usize = 200;
const APPENDS: usize = 200_000;
const TAPE_LINES: usize = 100_000;
const SEEKS: usize = 400;
const FRAMES: usize = 400;
const ROUNDS: usize = 5;
const WAKES: usize = 300;
const SETTLE: Duration = Duration::from_millis(2);
const NOTE: &str =
    "{\"t\":1765000000000,\"by\":\"lexer\",\"e\":{\"note\":{\"text\":\"Adding Span to Token\"}}}";

struct Measure {
    what: &'static str,
    how: String,
    each: Duration,
    worst: Duration,
}

fn spread(mut samples: Vec<Duration>) -> (Duration, Duration) {
    samples.sort_unstable();
    let at = |share: usize| samples[(samples.len() - 1) * share / 100];
    (at(50), at(99))
}

fn sampled(
    what: &'static str,
    how: impl Into<String>,
    runs: usize,
    mut run: impl FnMut(),
) -> Measure {
    let samples = (0..runs)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .collect();
    let (each, worst) = spread(samples);
    Measure {
        what,
        how: how.into(),
        each,
        worst,
    }
}

fn batched(
    what: &'static str,
    how: impl Into<String>,
    per_round: usize,
    mut run: impl FnMut(),
) -> Measure {
    let rounds: Vec<Duration> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..per_round {
                run();
            }
            start.elapsed() / u32::try_from(per_round).unwrap_or(u32::MAX)
        })
        .collect();
    let (each, worst) = (
        rounds.iter().copied().min().unwrap_or_default(),
        rounds.iter().copied().max().unwrap_or_default(),
    );
    Measure {
        what,
        how: how.into(),
        each,
        worst,
    }
}

fn shim(tape: &Path, program: &str, args: &[&str]) -> Option<Measure> {
    let call = || {
        Command::new(program)
            .args(args)
            .arg(NOTE)
            .arg(tape)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    if !call() {
        return None;
    }
    Some(sampled(
        "observe one tool call",
        format!("a `{program}` process per line"),
        SPAWNS,
        || {
            call();
        },
    ))
}

fn woken(dir: &Path) -> Result<Measure, String> {
    let tape = dir.join("wake.jsonl");
    let fault = |error: std::io::Error| error.to_string();
    let mut writer = OpenOptions::new()
        .append(true)
        .create(true)
        .open(&tape)
        .map_err(fault)?;
    let mut follow = Follow::open(&tape).map_err(fault)?;
    let (ready, go) = std::sync::mpsc::channel::<()>();
    let (sent, written) = std::sync::mpsc::channel::<Instant>();
    let line = format!("{NOTE}\n");
    let hand = std::thread::spawn(move || {
        while go.recv().is_ok() {
            std::thread::sleep(SETTLE);
            let at = Instant::now();
            let _ = writer.write(line.as_bytes());
            let _ = sent.send(at);
        }
    });
    let mut reel = Reel::default();
    let mut samples = Vec::with_capacity(WAKES);
    for _ in 0..WAKES {
        let _ = ready.send(());
        while follow.read(&mut reel).map_err(fault)? == 0 {
            follow.wait(Duration::from_secs(1));
        }
        let seen = Instant::now();
        if let Ok(at) = written.recv() {
            samples.push(seen.saturating_duration_since(at));
        }
    }
    drop(ready);
    let _ = hand.join();
    let (each, worst) = spread(samples);
    Ok(Measure {
        what: "a line written elsewhere reaches the fold",
        how: "another thread appends; the follower wakes on inotify, reads and folds".into(),
        each,
        worst,
    })
}

fn tape_bytes() -> Vec<u8> {
    let mut chaos = Chaos::new(11);
    chaos.closes = false;
    chaos.unruly = 6;
    chaos.replans = 1;
    let mut bytes = Vec::new();
    for line in chaos.tape(TAPE_LINES) {
        line.write(&mut bytes);
    }
    bytes
}

fn show(time: Duration) -> String {
    let nanos = time.as_nanos();
    match nanos {
        0..1_000 => format!("{nanos} ns"),
        1_000..1_000_000 => format!("{:.1} µs", nanos as f64 / 1e3),
        _ => format!("{:.2} ms", nanos as f64 / 1e6),
    }
}

pub fn run(only_frames: bool) -> Result<ExitCode, String> {
    let dir = std::env::temp_dir().join(format!("swarm-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let tape = dir.join("tape.jsonl");
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut rows: Vec<Measure> = Vec::new();

    if !only_frames {
        rows.extend(shim(
            &tape,
            "sh",
            &["-c", "printf '%s\\n' \"$0\" >> \"$1\""],
        ));
        rows.extend(shim(
            &tape,
            "python3",
            &[
                "-c",
                "import sys;open(sys.argv[2],'a').write(sys.argv[1]+'\\n')",
            ],
        ));
        rows.extend(shim(
            &tape,
            "node",
            &[
                "-e",
                "require('fs').appendFileSync(process.argv[2],process.argv[1]+'\\n')",
            ],
        ));
        rows.extend(shim(
            &tape,
            "bun",
            &[
                "-e",
                "require('fs').appendFileSync(process.argv[3],process.argv[2]+'\\n')",
            ],
        ));
        rows.push(sampled(
            "observe one tool call",
            "`swarm note`, one native process per line",
            SPAWNS,
            || {
                let _ = Command::new(&me)
                    .args(["note", "lexer", "Adding Span to Token", "--tape"])
                    .arg(&tape)
                    .status();
            },
        ));
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&tape)
            .map_err(|error| error.to_string())?;
        let line = format!("{NOTE}\n");
        rows.push(batched(
            "observe one tool call",
            "one `write` on a descriptor kept open (what the omp extension does)",
            APPENDS,
            || {
                let _ = file.write(line.as_bytes());
            },
        ));
        rows.push(sampled(
            "`swarm` cold start",
            "`swarm help`",
            SPAWNS,
            || {
                let _ = Command::new(&me).arg("help").stdout(Stdio::null()).status();
            },
        ));
    }

    if !only_frames {
        rows.push(woken(&dir)?);
    }

    let bytes = tape_bytes();
    let megabytes = bytes.len() as f64 / 1e6;
    let lines: Vec<Line> = bytes
        .split(|byte| *byte == b'\n')
        .filter_map(Line::parse)
        .collect();
    let per_line = |total: Duration| total / u32::try_from(TAPE_LINES).unwrap_or(u32::MAX);
    let whole = batched(
        "read a tape",
        format!("parse and fold {TAPE_LINES} lines ({megabytes:.1} MB)"),
        1,
        || {
            std::hint::black_box(Reel::from_bytes(&bytes));
        },
    );
    rows.push(Measure {
        what: "one line into the fold",
        how: "parse and apply, amortised over the tape".into(),
        each: per_line(whole.each),
        worst: per_line(whole.worst),
    });
    let apply = batched("apply only", "", 1, || {
        std::hint::black_box(Swarm::fold(&lines));
    });
    rows.push(Measure {
        what: "one line into the fold",
        how: "apply only, the line already parsed".into(),
        each: per_line(apply.each),
        worst: per_line(apply.worst),
    });
    rows.push(whole);

    let reel = Reel::from_bytes(&bytes);
    let applied: Vec<&Line> = reel.rows().iter().filter_map(Row::applied).collect();
    let mut rng = Rng::new(3);
    let targets: Vec<usize> = (0..SEEKS).map(|_| rng.below(reel.len())).collect();
    let mut next = targets.iter().cycle();
    rows.push(sampled(
        "seek to any line",
        "fold from the first line every time",
        SEEKS / 8,
        || {
            let upto = *next.next().unwrap_or(&0);
            let count = reel.rows()[..upto]
                .iter()
                .filter(|row| row.applied().is_some())
                .count();
            std::hint::black_box(Swarm::fold(applied[..count].iter().copied()));
        },
    ));
    let mut next = targets.iter().cycle();
    rows.push(sampled(
        "seek to any line",
        format!(
            "from the nearest of {} checkpoints",
            reel.len() / swarm_tape::reel::STRIDE
        ),
        SEEKS,
        || {
            std::hint::black_box(reel.at(*next.next().unwrap_or(&0)));
        },
    ));

    for frames in ui::bench(&bytes, FRAMES)? {
        let (each, worst) = spread(frames.took);
        rows.push(Measure {
            what: frames.what,
            how: format!(
                "{}: update {}, view {}, diff and encode {}, {} bytes",
                frames.how,
                show(frames.parts[0]),
                show(frames.parts[1]),
                show(frames.parts[2]),
                frames.bytes
            ),
            each,
            worst,
        });
    }

    println!("| What | How | Typical | Worst |");
    println!("|---|---|---|---|");
    for row in rows {
        println!(
            "| {} | {} | {} | {} |",
            row.what,
            row.how,
            show(row.each),
            show(row.worst)
        );
    }
    let _ = std::fs::remove_dir_all(dir);
    Ok(ExitCode::SUCCESS)
}
