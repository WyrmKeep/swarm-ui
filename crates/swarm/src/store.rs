use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use swarm_tape::{Line, Ms, Reel, Verdict};

pub fn now() -> Ms {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            Ms::try_from(since.as_millis()).unwrap_or(Ms::MAX)
        })
}

pub fn home() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if let Some(home) = var("SWARM_HOME") {
        return PathBuf::from(home);
    }
    if let Some(state) = var("XDG_STATE_HOME") {
        return PathBuf::from(state).join("swarm");
    }
    PathBuf::from(var("HOME").unwrap_or_default()).join(".local/state/swarm")
}

fn key(dir: &Path) -> String {
    let hash = dir
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

fn pointer(dir: &Path) -> PathBuf {
    home().join("by-dir").join(key(dir))
}

pub fn point(dir: &Path, tape: &Path) -> io::Result<()> {
    let pointer = pointer(dir);
    if let Some(parent) = pointer.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(pointer, tape.as_os_str().as_encoded_bytes())
}

pub fn pointed(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find_map(|dir| {
        let tape = PathBuf::from(fs::read_to_string(pointer(dir)).ok()?.trim());
        tape.is_file().then_some(tape)
    })
}

pub fn resolve(explicit: Option<&str>) -> Option<PathBuf> {
    explicit
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("SWARM_TAPE")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| pointed(&std::env::current_dir().ok()?))
}

pub fn create(title: &str) -> io::Result<PathBuf> {
    let slug: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("-");
    let dir = home().join("tapes");
    fs::create_dir_all(&dir)?;
    let tape = dir.join(format!("{}-{slug}.jsonl", now()));
    OpenOptions::new()
        .append(true)
        .create_new(true)
        .open(&tape)?;
    point(&std::env::current_dir()?, &tape)?;
    Ok(tape)
}

pub fn append(tape: &Path, line: &Line) -> io::Result<u64> {
    let bytes = line.to_bytes();
    let mut file = OpenOptions::new().append(true).create(true).open(tape)?;
    let mut sent = file.write(&bytes)?;
    while sent < bytes.len() {
        sent += file.write(&bytes[sent..])?;
    }
    file.stream_position()
}

pub fn read_to(tape: &Path, end: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(usize::try_from(end).unwrap_or(0));
    File::open(tape)?.take(end).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn load(tape: &Path) -> io::Result<Reel> {
    Ok(Reel::from_bytes(&fs::read(tape)?))
}

pub fn claim(tape: &Path, line: &Line) -> io::Result<(Reel, Verdict)> {
    let end = append(tape, line)?;
    let reel = Reel::from_bytes(&read_to(tape, end)?);
    let verdict = reel
        .rows()
        .last()
        .map_or(Verdict::Garbled, |row| row.verdict);
    Ok((reel, verdict))
}

pub struct Follow {
    file: File,
    offset: u64,
    watch: Watch,
}

impl Follow {
    pub fn open(tape: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::open(tape)?,
            offset: 0,
            watch: Watch::new(tape)?,
        })
    }

    pub fn read(&mut self, reel: &mut Reel) -> io::Result<usize> {
        let mut bytes = Vec::new();
        self.file.seek(SeekFrom::Start(self.offset))?;
        self.file.read_to_end(&mut bytes)?;
        self.offset += bytes.len() as u64;
        Ok(reel.feed(&bytes))
    }

    pub fn wait(&mut self, limit: Duration) -> bool {
        self.watch.wait(limit)
    }
}

#[cfg(target_os = "linux")]
pub struct Watch {
    fd: std::os::fd::OwnedFd,
}

#[cfg(target_os = "linux")]
impl Watch {
    pub fn new(path: &Path) -> io::Result<Self> {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let raw = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if raw < 0 {
            return Err(io::Error::last_os_error());
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let added =
            unsafe { libc::inotify_add_watch(fd.as_raw_fd(), name.as_ptr(), libc::IN_MODIFY) };
        if added < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { fd })
    }

    pub fn wait(&mut self, limit: Duration) -> bool {
        use std::os::fd::AsRawFd;
        let mut poll = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = libc::c_int::try_from(limit.as_millis()).unwrap_or(libc::c_int::MAX);
        let ready = unsafe { libc::poll(&raw mut poll, 1, millis) };
        if ready <= 0 {
            return false;
        }
        let mut drain = [0_u8; 4096];
        while unsafe { libc::read(self.fd.as_raw_fd(), drain.as_mut_ptr().cast(), drain.len()) } > 0
        {
        }
        true
    }
}

#[cfg(not(target_os = "linux"))]
pub struct Watch {
    path: PathBuf,
    size: u64,
}

#[cfg(not(target_os = "linux"))]
impl Watch {
    const TICK: Duration = Duration::from_millis(20);

    pub fn new(path: &Path) -> io::Result<Self> {
        Ok(Self {
            size: fs::metadata(path)?.len(),
            path: path.to_owned(),
        })
    }

    pub fn wait(&mut self, limit: Duration) -> bool {
        let until = std::time::Instant::now() + limit;
        loop {
            let size = fs::metadata(&self.path).map_or(self.size, |meta| meta.len());
            if size != self.size {
                self.size = size;
                return true;
            }
            if std::time::Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Self::TICK.min(limit));
        }
    }
}
