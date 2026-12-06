use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use swarm_tape::chaos::{Chaos, Rng, SEATS};
use swarm_tape::{Actor, Event, Line, Reel, Row, Stage, Swarm, Verdict};

const ROUNDS: u64 = 4;
const RACERS: usize = 128;
const WRITERS: usize = 64;
const DISPATCHERS: usize = 8;
const READERS: usize = 6;
const CLI_CALLS: usize = 24;
const REFRESH_EVERY: usize = 16;
const TEAR_PERCENT: usize = 3;
const NOISE_PERCENT: usize = 2;
const ECHO_PERCENT: usize = 3;
const DIE_PERCENT: usize = 25;
const ONE_IN: u64 = 8;
const SPAWNERS_ONE_IN: u64 = 32;
const UNRULY: usize = 30;
const MILD: usize = 3;
const REPLANS: usize = 2;
const NOISE: &[u8] = b"this line is not a tape line\n";

fn lines_per_writer() -> usize {
    std::env::var("SWARM_BREAKER_LINES")
        .ok()
        .and_then(|lines| lines.parse().ok())
        .unwrap_or(150)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("swarm-breaker-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir.join("tape.jsonl")
}

fn appender(tape: &Path) -> File {
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(tape)
        .expect("open for append")
}

fn read_all(tape: &Path) -> Vec<u8> {
    std::fs::read(tape).unwrap_or_default()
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
    let mut names = BTreeSet::new();
    for seat in swarm.seats() {
        assert!(names.insert(seat.name()), "two seats named {}", seat.name());
        assert!(
            swarm
                .threads()
                .iter()
                .any(|thread| thread.id == seat.thread())
        );
        assert_eq!(seat.run().is_some(), {
            let stage = seat.stage();
            stage.live()
                || matches!(stage, Stage::Done | Stage::Failed)
                || (stage == Stage::Cancelled && seat.run().is_some())
        });
    }
    if matches!(swarm, Swarm::Closed(_)) {
        assert_eq!(
            tally.live() + tally.waiting(),
            0,
            "a closed swarm holds a live seat"
        );
    }
}

struct Wrote {
    whole: AtomicUsize,
    noise: AtomicUsize,
    torn: AtomicUsize,
}

fn writer(tape: PathBuf, seed: u64, lines: usize, wrote: Arc<Wrote>) {
    let mut file = appender(&tape);
    let mut chaos = Chaos::new(seed);
    chaos.closes = false;
    chaos.spawns = seed.is_multiple_of(SPAWNERS_ONE_IN);
    chaos.unruly = if seed % ONE_IN == 1 { UNRULY } else { MILD };
    chaos.replans = if seed % ONE_IN == 2 { REPLANS } else { 0 };
    let mut rng = Rng::new(seed ^ 0xfeed);
    let mut view = Reel::default();
    for at in 0..lines {
        if at % REFRESH_EVERY == 0 {
            view = Reel::from_bytes(&read_all(&tape));
        }
        let bytes = chaos.line(view.live()).to_bytes();
        if rng.chance(TEAR_PERCENT) {
            let cut = 1 + rng.below(bytes.len() - 2);
            file.write_all(&bytes[..cut]).expect("torn write");
            wrote.torn.fetch_add(1, Ordering::Relaxed);
            if rng.chance(DIE_PERCENT) {
                return;
            }
            continue;
        }
        if rng.chance(NOISE_PERCENT) {
            file.write_all(NOISE).expect("noise");
            wrote.noise.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let copies = if rng.chance(ECHO_PERCENT) { 2 } else { 1 };
        for _ in 0..copies {
            assert_eq!(file.write(&bytes).expect("append"), bytes.len());
            wrote.whole.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn claim(file: &mut File, tape: &Path, line: &Line) -> Verdict {
    let bytes = line.to_bytes();
    assert_eq!(file.write(&bytes).expect("claim"), bytes.len());
    let end = file.stream_position().expect("position");
    let mut prefix = Vec::new();
    File::open(tape)
        .expect("read back")
        .take(end)
        .read_to_end(&mut prefix)
        .expect("prefix");
    Reel::from_bytes(&prefix)
        .rows()
        .last()
        .map_or(Verdict::Garbled, |row| row.verdict)
}

fn dispatcher(
    tape: PathBuf,
    id: usize,
    wrote: Arc<Wrote>,
    started: Arc<Mutex<BTreeMap<String, Vec<usize>>>>,
    storm: Arc<AtomicBool>,
) {
    let mut file = appender(&tape);
    let mut rng = Rng::new(id as u64 + 7_000);
    while storm.load(Ordering::Acquire) {
        let view = Reel::from_bytes(&read_all(&tape));
        let Swarm::Open(open) = view.live() else {
            thread::yield_now();
            continue;
        };
        let cast: Vec<(String, String)> = open
            .seats
            .iter()
            .filter_map(|seat| match &seat.life {
                swarm_tape::Life::Cast { profile } => Some((seat.name.clone(), profile.clone())),
                _ => None,
            })
            .collect();
        if cast.is_empty() {
            thread::yield_now();
            continue;
        }
        let (seat, profile) = rng.pick(&cast).clone();
        let line = Line {
            t: 1,
            by: Actor::Coordinator,
            e: Event::Spawn {
                seat: seat.clone(),
                profile,
                model: format!("dispatcher-{id}"),
            },
        };
        wrote.whole.fetch_add(1, Ordering::Relaxed);
        if claim(&mut file, &tape, &line) == Verdict::Applied {
            started
                .lock()
                .expect("lock")
                .entry(seat)
                .or_default()
                .push(id);
        }
    }
}

fn reader(tape: PathBuf, seed: u64, stop: Arc<AtomicBool>, restarts: Arc<AtomicUsize>) -> Swarm {
    let mut rng = Rng::new(seed);
    let mut reel = Reel::with_stride(1 + rng.below(40));
    let mut offset = 0_u64;
    let mut checked = 0;
    loop {
        let finishing = stop.load(Ordering::Acquire);
        let mut file = File::open(&tape).expect("reader open");
        file.seek(SeekFrom::Start(offset)).expect("seek");
        let mut chunk = vec![0_u8; 1 + rng.below(8192)];
        let got = file.read(&mut chunk).expect("read");
        offset += got as u64;
        reel.feed(&chunk[..got]);
        if reel.len() > checked {
            check(reel.live());
            let probe = rng.below(reel.len() + 1);
            check(&reel.at(probe));
            checked = reel.len();
        }
        if got == 0 && finishing {
            return reel.live().clone();
        }
        if !finishing && rng.chance(1) {
            restarts.fetch_add(1, Ordering::Relaxed);
            reel = Reel::with_stride(1 + rng.below(40));
            offset = 0;
            checked = 0;
        }
    }
}

fn accepted_spawns(rows: &[Row]) -> BTreeMap<String, Vec<String>> {
    let mut spawns: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in rows.iter().filter_map(Row::applied) {
        if let Event::Spawn { seat, model, .. } = &line.e {
            spawns.entry(seat.clone()).or_default().push(model.clone());
        }
    }
    spawns
}

fn storm(round: u64) {
    let tape = scratch(&format!("storm-{round}"));
    let _ = std::fs::remove_file(&tape);
    appender(&tape);
    let wrote = Arc::new(Wrote {
        whole: AtomicUsize::new(0),
        noise: AtomicUsize::new(0),
        torn: AtomicUsize::new(0),
    });
    let started = Arc::new(Mutex::new(BTreeMap::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let restarts = Arc::new(AtomicUsize::new(0));
    let lines = lines_per_writer();

    let readers: Vec<_> = (0..READERS)
        .map(|id| {
            let (tape, stop, restarts) = (tape.clone(), stop.clone(), restarts.clone());
            thread::spawn(move || reader(tape, round * 1000 + id as u64 + 900, stop, restarts))
        })
        .collect();
    let storm = Arc::new(AtomicBool::new(true));
    let hands: Vec<_> = (0..WRITERS)
        .map(|id| {
            let (tape, wrote) = (tape.clone(), wrote.clone());
            thread::spawn(move || writer(tape, round * 1000 + id as u64, lines, wrote))
        })
        .collect();
    let dispatchers: Vec<_> = (0..DISPATCHERS)
        .map(|id| {
            let (tape, wrote, started) = (tape.clone(), wrote.clone(), started.clone());
            let storm = storm.clone();
            thread::spawn(move || dispatcher(tape, id, wrote, started, storm))
        })
        .collect();
    let cli: Vec<_> = (0..CLI_CALLS)
        .map(|call| {
            let seat = SEATS[call % SEATS.len()];
            Command::new(env!("CARGO_BIN_EXE_swarm"))
                .args(["note", seat, "from", "another", "process", "--tape"])
                .arg(&tape)
                .spawn()
                .expect("swarm note")
        })
        .collect();
    for hand in hands {
        hand.join().expect("writer");
    }
    storm.store(false, Ordering::Release);
    for hand in dispatchers {
        hand.join().expect("dispatcher");
    }
    for mut child in cli {
        assert!(child.wait().expect("cli").success());
    }
    let closing = Line {
        t: 2,
        by: Actor::User,
        e: Event::Close {
            outcome: "The storm is over.".into(),
        },
    };
    assert_eq!(
        claim(&mut appender(&tape), &tape, &closing),
        Verdict::Applied
    );
    stop.store(true, Ordering::Release);
    let seen: Vec<Swarm> = readers
        .into_iter()
        .map(|reader| reader.join().expect("reader"))
        .collect();

    let bytes = read_all(&tape);
    let whole = Reel::from_bytes(&bytes);
    assert!(matches!(whole.live(), Swarm::Closed(_)));
    let mut dribbled = Reel::with_stride(3);
    for chunk in bytes.chunks(7) {
        dribbled.feed(chunk);
    }
    let from_zero = Swarm::fold(whole.rows().iter().filter_map(Row::applied));
    assert_eq!(whole.live(), &from_zero);
    assert_eq!(dribbled.live(), &from_zero);
    assert_eq!(whole.at(whole.len()), from_zero);
    for state in &seen {
        assert_eq!(
            state, &from_zero,
            "a reader that died and came back disagrees"
        );
    }
    for (at, row) in whole.rows().iter().enumerate().step_by(97) {
        assert_eq!(row.verdict, dribbled.rows()[at].verdict);
        assert_eq!(whole.at(at), dribbled.at(at));
    }

    let garbled = whole
        .rows()
        .iter()
        .filter(|row| row.verdict == Verdict::Garbled)
        .count();
    let parsed = whole.len() - garbled;
    let expected = wrote.whole.load(Ordering::Relaxed) + CLI_CALLS + 1;
    assert_eq!(parsed, expected, "a whole line was lost or invented");
    assert_eq!(garbled, wrote.noise.load(Ordering::Relaxed));
    assert!(wrote.torn.load(Ordering::Relaxed) > WRITERS);
    assert!(restarts.load(Ordering::Relaxed) > 0);

    let spawns = accepted_spawns(whole.rows());
    let started = started.lock().expect("lock");
    for (seat, models) in &spawns {
        assert_eq!(
            models.len(),
            1,
            "{seat} was started {} times on paper",
            models.len()
        );
    }
    for (seat, winners) in started.iter() {
        assert_eq!(winners.len(), 1, "{seat} had {} processes", winners.len());
        assert_eq!(
            spawns.get(seat).map(|models| models[0].as_str()),
            Some(format!("dispatcher-{}", winners[0]).as_str())
        );
    }
    for (seat, models) in &spawns {
        if let Some(id) = models[0].strip_prefix("dispatcher-") {
            assert_eq!(
                started.get(seat).map(|winners| winners[0].to_string()),
                Some(id.to_owned()),
                "the tape accepted a claim its dispatcher never learned about"
            );
        }
    }
    eprintln!(
        "breaker: {} bytes, {parsed} lines, {garbled} noise, {} torn, {} restarts, {} claims won, {} rejected",
        bytes.len(),
        wrote.torn.load(Ordering::Relaxed),
        restarts.load(Ordering::Relaxed),
        started.len(),
        whole.rejected() - garbled,
    );
}

#[test]
fn sixty_four_writers_torn_lines_liars_and_dying_readers() {
    for round in 0..ROUNDS {
        storm(round);
    }
}

#[test]
fn one_process_per_seat_however_many_race_for_it() {
    let tape = scratch("race");
    let _ = std::fs::remove_file(&tape);
    let mut file = appender(&tape);
    let seat = |name: &str| swarm_tape::SeatSpec {
        name: name.to_owned(),
        thread: "x".into(),
        task: "work".into(),
        needs: Vec::new(),
        after: Vec::new(),
        owns: Vec::new(),
        check: String::new(),
    };
    let setup = [
        (
            Actor::Coordinator,
            Event::Plan(swarm_tape::Plan {
                goal: swarm_tape::Goal {
                    title: "Race".into(),
                    line: String::new(),
                },
                threads: vec![swarm_tape::Thread {
                    id: "x".into(),
                    title: "x".into(),
                    goal: String::new(),
                }],
                seats: SEATS.iter().map(|name| seat(name)).collect(),
            }),
        ),
        (
            Actor::Coordinator,
            Event::Offer(swarm_tape::Offer {
                profiles: swarm_tape::chaos::profiles(),
                picks: BTreeMap::new(),
            }),
        ),
        (
            Actor::User,
            Event::Confirm {
                cast: SEATS
                    .iter()
                    .map(|name| ((*name).to_owned(), "swift".to_owned()))
                    .collect(),
                budget: None,
            },
        ),
    ];
    for (by, e) in setup {
        assert_eq!(
            claim(&mut file, &tape, &Line { t: 1, by, e }),
            Verdict::Applied
        );
    }
    let gate = Arc::new(std::sync::Barrier::new(RACERS));
    let racers: Vec<_> = (0..RACERS)
        .map(|id| {
            let (tape, gate) = (tape.clone(), gate.clone());
            thread::spawn(move || {
                let mut file = appender(&tape);
                let mut rng = Rng::new(id as u64);
                let mut order: Vec<&str> = SEATS.to_vec();
                for at in (1..order.len()).rev() {
                    order.swap(at, rng.below(at + 1));
                }
                gate.wait();
                order
                    .into_iter()
                    .filter(|seat| {
                        let line = Line {
                            t: 2,
                            by: Actor::Coordinator,
                            e: Event::Spawn {
                                seat: (*seat).to_owned(),
                                profile: "swift".into(),
                                model: format!("racer-{id}"),
                            },
                        };
                        claim(&mut file, &tape, &line) == Verdict::Applied
                    })
                    .map(str::to_owned)
                    .collect::<Vec<String>>()
            })
        })
        .collect();
    let mut winners: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (id, racer) in racers.into_iter().enumerate() {
        for seat in racer.join().expect("racer") {
            winners.entry(seat).or_default().push(id);
        }
    }
    let reel = Reel::from_bytes(&read_all(&tape));
    let spawns = accepted_spawns(reel.rows());
    assert_eq!(winners.len(), SEATS.len());
    for seat in SEATS {
        assert_eq!(
            winners[seat].len(),
            1,
            "{seat} was started {} times",
            winners[seat].len()
        );
        assert_eq!(spawns[seat], [format!("racer-{}", winners[seat][0])]);
        assert_eq!(
            reel.live().seat(seat).map(|seat| seat.stage()),
            Some(Stage::Spawning)
        );
    }
    assert_eq!(reel.len(), 3 + RACERS * SEATS.len());
    assert_eq!(reel.rejected(), (RACERS - 1) * SEATS.len());
}
