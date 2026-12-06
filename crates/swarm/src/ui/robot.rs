use swarm_tape::Phase;
use tern_sdk::ui::Tone;

pub const CSS: &str = include_str!("robot.css");
pub const SHEET: &str = "swarm";
pub const SCREEN: &str = "swarm.screen";
pub const STILL: &str = "still";
pub const TICKS: [&str; 2] = ["a", "b"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Asleep,
    Thinking,
    Waving,
    Working,
    Shrugging,
    Alarmed,
    Cheering,
}

macro_rules! sprite {
    ($name:literal) => {
        (
            include_bytes!(concat!("../../../../assets/robot/", $name, ".webp")).as_slice(),
            include_bytes!(concat!("../../../../assets/robot/", $name, ".light.webp")).as_slice(),
        )
    };
}

impl Pose {
    pub fn of(phase: Phase) -> (Self, Tone) {
        match phase {
            Phase::Empty => (Self::Asleep, Tone::Muted),
            Phase::Planning => (Self::Thinking, Tone::Accent),
            Phase::Preflight => (Self::Thinking, Tone::Pending),
            Phase::Spawning => (Self::Waving, Tone::Accent),
            Phase::Active => (Self::Working, Tone::Accent),
            Phase::Stalled => (Self::Shrugging, Tone::Warning),
            Phase::Error => (Self::Alarmed, Tone::Error),
            Phase::Complete => (Self::Cheering, Tone::Success),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Asleep => "asleep",
            Self::Thinking => "thinking",
            Self::Waving => "waving",
            Self::Working => "working",
            Self::Shrugging => "shrugging",
            Self::Alarmed => "alarmed",
            Self::Cheering => "cheering",
        }
    }

    pub fn alt(self) -> &'static str {
        match self {
            Self::Asleep => "The robot is asleep: no swarm yet",
            Self::Thinking => "The robot is thinking",
            Self::Waving => "The robot waves the workers in",
            Self::Working => "The robot is working",
            Self::Shrugging => "The robot shrugs: the swarm went quiet",
            Self::Alarmed => "The robot is alarmed: something failed",
            Self::Cheering => "The robot cheers: the swarm is complete",
        }
    }

    pub fn sprite(self) -> (&'static [u8], &'static [u8]) {
        match self {
            Self::Asleep => sprite!("asleep"),
            Self::Thinking => sprite!("thinking"),
            Self::Waving => sprite!("waving"),
            Self::Working => sprite!("working"),
            Self::Shrugging => sprite!("shrugging"),
            Self::Alarmed => sprite!("alarmed"),
            Self::Cheering => sprite!("cheering"),
        }
    }
}

pub fn side(webp: &[u8]) -> Option<(f64, f64)> {
    let le = |bytes: &[u8]| {
        bytes
            .iter()
            .rev()
            .fold(0_u32, |value, byte| value << 8 | u32::from(*byte))
    };
    let (width, height) = match webp.get(12..16)? {
        b"VP8X" => (le(webp.get(24..27)?) + 1, le(webp.get(27..30)?) + 1),
        b"VP8L" => {
            let bits = le(webp.get(21..25)?);
            ((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1)
        }
        b"VP8 " => (
            le(webp.get(26..28)?) & 0x3fff,
            le(webp.get(28..30)?) & 0x3fff,
        ),
        _ => return None,
    };
    Some((f64::from(width), f64::from(height)))
}
