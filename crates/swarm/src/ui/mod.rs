mod app;
mod demo;
mod graph;
mod page;
mod robot;

use std::cell::Cell;
use std::collections::hash_map::Entry;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use swarm_tape::{Phase, Reel};
use tern_sdk::term::Terminal;
use tern_sdk::wire::RevealAt;
use tern_sdk::{Font, Input, Options, Session, SurfaceOptions, Waker};

use self::app::{App, Lens, Msg, Source};
use self::page::{Blobs, Picture};
use self::robot::Pose;
use crate::cmd::Args;
use crate::store::{self, Follow, Watch};
use crate::text;

const MIME: &str = "image/webp";
const DEFAULT_CELL_W: f64 = 8.0;
const BENCH_COLS: u32 = 175;
const BENCH_CELL_W: f64 = 8.0;
const PROGRAM_STATUS: u32 = 7501;
const HIDE_CARET: &[u8] = b"\x1b[?25l";
const SHOW_CARET: &[u8] = b"\x1b[?25h";
const SINK_APC: u32 = 1 << 20;
const SINK_CREDITS: u32 = 1 << 20;
const SINK_COLS: u32 = 160;
const ROOMY_ROWS: u16 = 36;

fn fault(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn demo_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for line in demo::tape(store::now()) {
        line.write(&mut bytes);
    }
    bytes
}

fn follow(path: PathBuf, waker: Option<&Waker>, watching: &Arc<AtomicU64>) -> Source {
    let Ok(follow) = Follow::open(&path) else {
        return Source::Nothing;
    };
    let mine = watching.fetch_add(1, Ordering::AcqRel) + 1;
    if let (Some(waker), Ok(mut watch)) = (waker.cloned(), Watch::new(&path)) {
        let watching = watching.clone();
        std::thread::spawn(move || {
            while watching.load(Ordering::Acquire) == mine {
                if watch.wait(app::POLL) {
                    waker.wake();
                }
            }
        });
    }
    Source::Tape { path, follow }
}

fn tall() -> bool {
    let mut size = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let read = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut size) };
    read == 0 && size.ws_row >= ROOMY_ROWS
}

fn heed_pointers(waker: Option<&Waker>) {
    let watch = store::pointers().and_then(|dir| Watch::new(&dir));
    let (Some(waker), Ok(mut watch)) = (waker.cloned(), watch) else {
        return;
    };
    std::thread::spawn(move || {
        loop {
            if watch.wait(app::POLL) {
                waker.wake();
            }
        }
    });
}

fn roam(app: &mut App, waker: Option<&Waker>, watching: &Arc<AtomicU64>) -> bool {
    if !app.roaming {
        return false;
    }
    let found = std::env::current_dir()
        .ok()
        .and_then(|here| store::pointed(&here));
    match found {
        Some(path) if app.seen() != Some(path.as_path()) => {
            app.attach(follow(path, waker, watching));
            true
        }
        _ => false,
    }
}

fn standing(app: &App) -> &'static str {
    match app.live_phase() {
        Phase::Preflight => "blocked",
        Phase::Planning | Phase::Spawning | Phase::Active => "working",
        Phase::Empty | Phase::Stalled | Phase::Error | Phase::Complete => "idle",
    }
}

fn plain(args: &Args) -> ExitCode {
    let reel = if args.has("demo") {
        Reel::from_bytes(&demo_bytes())
    } else {
        store::resolve(args.flag("tape"))
            .and_then(|tape| store::load(&tape).ok())
            .unwrap_or_default()
    };
    print!("{}", text::status(reel.live(), store::now(), args.stall()));
    ExitCode::SUCCESS
}

pub fn run(args: &Args) -> Result<ExitCode, String> {
    let Some(mut session) = Session::<Msg>::connect(Options::new().app("swarm")).map_err(fault)?
    else {
        return Ok(plain(args));
    };
    let waker = session.waker();
    let still = args.has("still") || session.caps().reduce_motion;
    let mut app = App::new(Source::Nothing, args.stall(), still);
    let watching = Arc::new(AtomicU64::new(0));
    if args.has("demo") {
        app.start_demo();
    } else if let Some(path) = store::pinned(args.flag("tape")) {
        app.attach(follow(path, waker.as_ref(), &watching));
    } else {
        app.roaming = true;
        roam(&mut app, waker.as_ref(), &watching);
        heed_pointers(waker.as_ref());
    }
    let surface = session
        .open(
            SurfaceOptions::screen()
                .title("Swarm")
                .role("swarm")
                .font(Font::Sans)
                .closable(true),
        )
        .map_err(fault)?;
    session
        .stylesheet(surface, robot::SHEET, Some(robot::CSS))
        .map_err(fault)?;
    session
        .stylesheet(surface, graph::SHEET, Some(graph::CSS))
        .map_err(fault)?;
    let mut blobs = Blobs::default();
    let mut reported = "";
    let mut shown: (Option<String>, Option<String>) = (None, None);
    session.write_raw(HIDE_CARET).map_err(fault)?;
    loop {
        app.still = args.has("still") || session.caps().reduce_motion;
        app.tall = tall();
        app.cols = session.caps().cols;
        app.cell_w = session.caps().cell.map_or(DEFAULT_CELL_W, |cell| cell.w);
        let state = standing(&app);
        if state != reported {
            session
                .write_raw(format!("\x1b]{PROGRAM_STATUS};state={state}\x1b\\").as_bytes())
                .map_err(fault)?;
            reported = state;
        }
        let pose = Pose::of(app.phase()).0;
        if let Entry::Vacant(slot) = blobs.poses.entry(pose) {
            let (body, light) = pose.sprite();
            let body = session.blob(body.to_vec(), Some(MIME)).map_err(fault)?;
            let light = session.blob(light.to_vec(), Some(MIME)).map_err(fault)?;
            slot.insert((body, light));
        }
        drawn(&mut session, &app, &mut blobs)?;
        session
            .render(surface, page::view(&app, &blobs))
            .map_err(fault)?;
        let sought = (page::anchor(&app), app.unfolded.clone());
        if let Some(id) = sought.0.as_deref().filter(|_| sought != shown) {
            session
                .reveal(surface, id, RevealAt::Nearest)
                .map_err(fault)?;
        }
        shown = sought;
        loop {
            let wait = app.wake_in(Instant::now());
            match session.next(wait).map_err(fault)? {
                None => {
                    let seen = |app: &App| {
                        (
                            app.reel.len(),
                            app.beat(),
                            app.phase(),
                            app.live_phase(),
                            app.play.is_some(),
                            app.tall,
                        )
                    };
                    let before = seen(&app);
                    app.wall = store::now();
                    let moved = roam(&mut app, waker.as_ref(), &watching);
                    app.load();
                    app.tick(Instant::now());
                    app.tall = tall();
                    let after = seen(&app);
                    if !moved && before == after {
                        continue;
                    }
                }
                Some(Input::Msg(msg, _)) => app.update(msg),
                Some(Input::Key(key)) => {
                    if !app.key(&key) {
                        session.write_raw(SHOW_CARET).map_err(fault)?;
                        return session.close().map(|()| ExitCode::SUCCESS).map_err(fault);
                    }
                }
                Some(Input::Event(_)) => {}
                Some(Input::Clipboard(_)) => continue,
            }
            app.wall = store::now();
            break;
        }
    }
}

pub struct Frames {
    pub what: &'static str,
    pub how: &'static str,
    pub took: Vec<Duration>,
    pub parts: [Duration; 3],
    pub bytes: usize,
}

struct Sink {
    wrote: Rc<Cell<usize>>,
    answer: Option<Vec<u8>>,
}

impl Terminal for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.wrote.set(self.wrote.get() + bytes.len());
        Ok(())
    }

    fn read(&mut self, buffer: &mut [u8], _wait: Option<Duration>) -> io::Result<Option<usize>> {
        Ok(self.answer.take().map(|answer| {
            buffer[..answer.len()].copy_from_slice(&answer);
            answer.len()
        }))
    }
}

fn loaded(bytes: &[u8], lens: Lens) -> App {
    let mut app = App::new(Source::Demo { over: None }, text::STALL_AFTER, true);
    app.feed(bytes);
    app.lens = lens;
    app.tall = true;
    app.cols = BENCH_COLS;
    app.cell_w = BENCH_CELL_W;
    app
}

fn drawn(session: &mut Session<Msg>, app: &App, blobs: &mut Blobs) -> Result<(), String> {
    blobs.graph = None;
    if app.lens != Lens::Graph {
        return Ok(());
    }
    let Some(drawing) = page::drawing(app) else {
        return Ok(());
    };
    let id = session
        .blob(drawing.svg.into_bytes(), Some(graph::MIME))
        .map_err(fault)?;
    blobs.graph = Some(Picture {
        id,
        width: drawing.width,
        height: drawing.height,
        alt: drawing.alt,
    });
    Ok(())
}

fn frames(
    what: &'static str,
    how: &'static str,
    runs: usize,
    mut app: App,
    mut advance: impl FnMut(&mut App),
) -> Result<Frames, String> {
    let wrote = Rc::new(Cell::new(0));
    let hello = serde_json::json!({
        "r": "hello", "v": 1, "term": "bench", "ver": "0", "kinds": [], "features": ["font"],
        "apc": SINK_APC, "credits": SINK_CREDITS, "cols": SINK_COLS, "dark": true,
        "reduceMotion": true,
    });
    let sink = Sink {
        wrote: wrote.clone(),
        answer: Some(format!("\x1b_tsp;r;{hello}\x1b\\\x1b[?62;52;c").into_bytes()),
    };
    let mut session = Session::<Msg>::with_terminal(sink, Options::new().app("swarm").record(None))
        .map_err(fault)?
        .ok_or("the sink did not answer")?;
    let surface = session
        .open(SurfaceOptions::screen().font(Font::Sans).listen(false))
        .map_err(fault)?;
    let mut blobs = Blobs::default();
    drawn(&mut session, &app, &mut blobs)?;
    session
        .render(surface, page::view(&app, &blobs))
        .map_err(fault)?;
    wrote.set(0);
    let mut took = Vec::with_capacity(runs);
    let mut parts = [Duration::ZERO; 3];
    for _ in 0..runs {
        let start = Instant::now();
        advance(&mut app);
        let advanced = Instant::now();
        drawn(&mut session, &app, &mut blobs)?;
        let view = page::view(&app, &blobs);
        let built = Instant::now();
        session.render(surface, view).map_err(fault)?;
        let sent = Instant::now();
        parts[0] += advanced - start;
        parts[1] += built - advanced;
        parts[2] += sent - built;
        took.push(sent - start);
    }
    let share = u32::try_from(runs.max(1)).unwrap_or(u32::MAX);
    Ok(Frames {
        what,
        how,
        took,
        parts: parts.map(|part| part / share),
        bytes: wrote.get() / runs.max(1),
    })
}

pub fn bench(tape: &[u8], runs: usize) -> Result<Vec<Frames>, String> {
    let presses = || {
        let mut down = true;
        move |app: &mut App| {
            app.key(&tern_sdk::Key::named(if down { "j" } else { "k" }));
            down = !down;
        }
    };
    let mut rest = tape.to_vec();
    rest.reverse();
    let rewound = |lens| {
        let mut app = loaded(tape, lens);
        app.update(Msg::First);
        app
    };
    Ok(vec![
        frames(
            "a key press to the frame",
            "move the selection in Members (demo tape)",
            runs,
            loaded(&demo_bytes(), Lens::Members),
            presses(),
        )?,
        frames(
            "a key press to the frame",
            "move the selection in Graph (demo tape)",
            runs,
            loaded(&demo_bytes(), Lens::Graph),
            presses(),
        )?,
        frames(
            "a new line to the frame",
            "live on Overview while the long tape arrives line by line",
            runs,
            loaded(&[], Lens::Overview),
            |app| {
                let end = rest.iter().rposition(|byte| *byte == b'\n').unwrap_or(0);
                let mut line = rest.split_off(end);
                line.reverse();
                app.feed(&line);
            },
        )?,
        frames(
            "a replay step to the frame",
            "Board with 100 lines in view, on the long tape",
            runs,
            rewound(Lens::Board),
            |app| app.update(Msg::Forward),
        )?,
        frames(
            "a replay step to the frame",
            "Tape lens on the long tape",
            runs,
            rewound(Lens::Tape),
            |app| app.update(Msg::Forward),
        )?,
    ])
}
