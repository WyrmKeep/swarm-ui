use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SLUG_WORDS: usize = 6;
const OWNER_ONLY_DIR: u32 = 0o700;
const OWNER_ONLY_FILE: u32 = 0o600;
const DRAIN: usize = 4096;
const POINTERS: &str = "by-dir";
const TAPES: &str = "tapes";
const BROKER: &str = "SWARM_BROKER";
const BROKER_PATIENCE: Duration = Duration::from_secs(5);

fn key(dir: &Path) -> String {
    let hash = dir
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(FNV_BASIS, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
        });
    format!("{hash:016x}")
}

fn pointer(dir: &Path) -> PathBuf {
    home().join(POINTERS).join(key(dir))
}

pub fn pointers() -> io::Result<PathBuf> {
    let dir = home().join(POINTERS);
    private_dir(&dir)?;
    Ok(dir)
}

fn private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(OWNER_ONLY_DIR)
        .create(dir)
}

pub fn point(dir: &Path, tape: &Path) -> io::Result<()> {
    let pointer = pointer(dir);
    if let Some(parent) = pointer.parent() {
        private_dir(parent)?;
    }
    fs::write(pointer, tape.as_os_str().as_encoded_bytes())
}

pub fn pointed(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find_map(|dir| {
        let tape = PathBuf::from(fs::read_to_string(pointer(dir)).ok()?.trim());
        tape.is_file().then_some(tape)
    })
}

pub fn pinned(explicit: Option<&str>) -> Option<PathBuf> {
    explicit.map(PathBuf::from).or_else(|| {
        std::env::var_os("SWARM_TAPE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    })
}

pub fn resolve(explicit: Option<&str>) -> Option<PathBuf> {
    pinned(explicit).or_else(|| pointed(&std::env::current_dir().ok()?))
}

fn slug(title: &str) -> String {
    title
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
        .take(SLUG_WORDS)
        .collect::<Vec<_>>()
        .join("-")
}

pub fn tapes() -> PathBuf {
    home().join(TAPES)
}

pub fn recent(count: usize) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(tapes()) else {
        return Vec::new();
    };
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            meta.is_file()
                .then_some((meta.modified().ok()?, entry.path()))
        })
        .collect();
    files.sort_by(|one, other| other.cmp(one));
    files
        .into_iter()
        .take(count)
        .map(|(_, tape)| tape)
        .collect()
}

pub fn create(title: &str, at: Option<&str>) -> io::Result<PathBuf> {
    use std::os::unix::fs::OpenOptionsExt;
    let tape = match at {
        Some(path) => PathBuf::from(path),
        None => tapes().join(format!("{}-{}.jsonl", now(), slug(title))),
    };
    if let Some(parent) = tape.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        private_dir(parent)?;
    }
    OpenOptions::new()
        .append(true)
        .create_new(true)
        .mode(OWNER_ONLY_FILE)
        .open(&tape)?;
    point(&std::env::current_dir()?, &tape)?;
    Ok(tape)
}

#[derive(serde::Serialize)]
struct Ask<'a> {
    tape: &'a Path,
    line: &'a Line,
}

#[derive(serde::Deserialize)]
struct Answer {
    ok: bool,
    #[serde(default)]
    end: u64,
    #[serde(default)]
    error: String,
}

fn relay(broker: &Path, tape: &Path, line: &Line) -> io::Result<u64> {
    use std::os::unix::net::UnixStream;
    let tape = fs::canonicalize(tape)?;
    let mut ask = serde_json::to_vec(&Ask { tape: &tape, line })?;
    ask.push(b'\n');
    let mut stream = UnixStream::connect(broker)?;
    stream.write_all(&ask)?;
    let until = Instant::now() + BROKER_PATIENCE;
    let mut reply = Vec::new();
    let mut chunk = [0_u8; DRAIN];
    while !reply.contains(&b'\n') {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut chunk)? {
            0 => break,
            read => reply.extend_from_slice(&chunk[..read]),
        }
    }
    let first = reply
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    let answer: Answer = serde_json::from_slice(first)?;
    if answer.ok {
        Ok(answer.end)
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            answer.error,
        ))
    }
}

pub fn append(tape: &Path, line: &Line) -> io::Result<u64> {
    if let Some(broker) = std::env::var_os(BROKER).filter(|value| !value.is_empty()) {
        return relay(Path::new(&broker), tape, line);
    }
    let bytes = line.to_bytes();
    let mut file = OpenOptions::new().append(true).open(tape)?;
    if file.write(&bytes)? != bytes.len() {
        return Err(io::ErrorKind::WriteZero.into());
    }
    file.stream_position()
}

pub fn read_to(tape: &Path, end: u64) -> io::Result<Vec<u8>> {
    let file = File::open(tape)?;
    if end > file.metadata()?.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the tape is shorter than the position its writer reported",
        ));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(end).unwrap_or(0));
    file.take(end).read_to_end(&mut bytes)?;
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
        .iter()
        .rev()
        .find(|row| row.line.as_ref() == Some(line))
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
        let mut drain = [0_u8; DRAIN];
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
