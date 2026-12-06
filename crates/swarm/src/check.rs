use std::io::{self, PipeReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use swarm_tape::{Checked, Ms};

pub const TIMED_OUT_STATUS: i32 = 124;
const SIGNALLED_BASE: i32 = 128;
const SHELL: &str = "sh";
const SEAT_VARIABLE: &str = "SWARM_SEAT";
const TICK: Duration = Duration::from_millis(50);
const CHUNK: usize = 8 * 1024;
const TAIL_BYTES: usize = 32 * 1024;
const TAIL_LINES: usize = 20;
const FORWARDED: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

pub struct Ran {
    pub exit: i32,
    pub ms: Ms,
    pub tail: String,
}

impl Ran {
    pub fn passed(&self) -> bool {
        self.exit == 0
    }

    pub fn proof(&self) -> Checked {
        Checked {
            exit: self.exit,
            ms: self.ms,
        }
    }
}

#[derive(Default)]
struct Tail {
    bytes: Vec<u8>,
    cut: bool,
}

impl Tail {
    fn push(&mut self, chunk: &[u8]) {
        self.bytes.extend_from_slice(chunk);
        if let Some(excess) = self.bytes.len().checked_sub(TAIL_BYTES) {
            self.bytes.drain(..excess);
            self.cut = true;
        }
    }

    fn lines(&self) -> String {
        let text = String::from_utf8_lossy(&self.bytes);
        let mut lines: Vec<&str> = text.lines().collect();
        if self.cut && lines.len() > 1 {
            lines.remove(0);
        }
        lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")
    }
}

#[derive(PartialEq, Eq)]
enum Flow {
    Idle,
    Data,
    Closed,
}

fn pump(reader: &mut PipeReader, wait: Duration, tail: &mut Tail) -> io::Result<Flow> {
    let mut ready = libc::pollfd {
        fd: reader.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let millis = libc::c_int::try_from(wait.as_millis()).unwrap_or(libc::c_int::MAX);
    if unsafe { libc::poll(&raw mut ready, 1, millis) } <= 0 {
        return Ok(Flow::Idle);
    }
    let mut chunk = [0_u8; CHUNK];
    let count = reader.read(&mut chunk)?;
    if count == 0 {
        return Ok(Flow::Closed);
    }
    let mut out = io::stdout().lock();
    let _ = out.write_all(&chunk[..count]).and_then(|()| out.flush());
    tail.push(&chunk[..count]);
    Ok(Flow::Data)
}

fn kill_group(group: libc::pid_t) {
    unsafe { libc::kill(-group, libc::SIGKILL) };
}

fn elapsed(since: Instant) -> Ms {
    Ms::try_from(since.elapsed().as_millis()).unwrap_or(Ms::MAX)
}

static SIGNALLED: AtomicI32 = AtomicI32::new(0);

extern "C" fn remember(signal: libc::c_int) {
    SIGNALLED.store(signal, Ordering::Relaxed);
}

struct Forwarding {
    was: [libc::sighandler_t; FORWARDED.len()],
}

impl Forwarding {
    fn start() -> Self {
        SIGNALLED.store(0, Ordering::Relaxed);
        let handler = remember as *const () as libc::sighandler_t;
        let was = FORWARDED.map(|signal| {
            let was = unsafe { libc::signal(signal, handler) };
            if was == libc::SIG_IGN {
                unsafe { libc::signal(signal, libc::SIG_IGN) };
            }
            was
        });
        Self { was }
    }
}

impl Drop for Forwarding {
    fn drop(&mut self) {
        for (signal, was) in FORWARDED.into_iter().zip(self.was) {
            unsafe { libc::signal(signal, was) };
        }
    }
}

#[derive(Clone, Copy)]
enum Stop {
    Exited,
    TimedOut,
    Signalled(libc::c_int),
}

pub fn run(command: &str, seat: &str, limit: Duration) -> io::Result<Ran> {
    let forwarding = Forwarding::start();
    let (mut reader, writer) = io::pipe()?;
    let mut child = Command::new(SHELL)
        .args(["-c", command])
        .env(SEAT_VARIABLE, seat)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer)
        .process_group(0)
        .spawn()?;
    let group = libc::pid_t::try_from(child.id())
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let started = Instant::now();
    let mut tail = Tail::default();
    let mut open = true;
    let (status, stop) = loop {
        let left = limit.saturating_sub(started.elapsed());
        if open {
            open = pump(&mut reader, TICK.min(left), &mut tail)? != Flow::Closed;
        } else {
            std::thread::sleep(TICK.min(left));
        }
        let exited = child.try_wait()?;
        let stop = match (&exited, SIGNALLED.load(Ordering::Relaxed)) {
            (Some(_), _) => Stop::Exited,
            (None, 0) if started.elapsed() < limit => continue,
            (None, 0) => Stop::TimedOut,
            (None, signal) => Stop::Signalled(signal),
        };
        kill_group(group);
        let status = match exited {
            Some(status) => status,
            None => child.wait()?,
        };
        while open && pump(&mut reader, Duration::ZERO, &mut tail)? == Flow::Data {}
        break (status, stop);
    };
    let exit = match stop {
        Stop::TimedOut => TIMED_OUT_STATUS,
        Stop::Signalled(signal) => {
            drop(forwarding);
            unsafe { libc::raise(signal) };
            SIGNALLED_BASE.saturating_add(signal)
        }
        Stop::Exited => status
            .code()
            .unwrap_or_else(|| SIGNALLED_BASE.saturating_add(status.signal().unwrap_or_default())),
    };
    Ok(Ran {
        exit,
        ms: elapsed(started),
        tail: tail.lines(),
    })
}
