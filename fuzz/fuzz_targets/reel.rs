#![no_main]

use libfuzzer_sys::fuzz_target;
use swarm_tape::{Reel, Swarm, Verdict};

const REPLAY_STRIDE: usize = 5;
const CHUNK_BASE: usize = 1;
const CHUNK_SPAN: usize = 29;

fn width(data: &[u8], at: usize) -> usize {
    let mixed = usize::from(data[at])
        .wrapping_add(at)
        .wrapping_add(data.len());
    CHUNK_BASE + mixed % CHUNK_SPAN
}

fn chunked(data: &[u8]) -> Reel {
    let mut reel = Reel::with_stride(REPLAY_STRIDE);
    let mut at = 0;
    while at < data.len() {
        let end = at.saturating_add(width(data, at)).min(data.len());
        reel.feed(&data[at..end]);
        at = end;
    }
    reel
}

fuzz_target!(|data: &[u8]| {
    let mut whole = Reel::with_stride(REPLAY_STRIDE);
    whole.feed(data);
    let split = chunked(data);
    assert_eq!(whole.rows(), split.rows());
    assert_eq!(whole.live(), split.live());
    assert_eq!(whole.pending(), split.pending());
    let rejected = whole
        .rows()
        .iter()
        .filter(|row| row.verdict != Verdict::Applied)
        .count();
    assert_eq!(whole.rejected(), rejected);
    let mut expected = Swarm::Empty;
    assert_eq!(whole.at(0), expected);
    for (at, row) in whole.rows().iter().enumerate() {
        if let Some(line) = row.applied() {
            assert!(expected.apply(line).is_ok());
        }
        assert_eq!(whole.at(at + 1), expected);
    }
});
