#![no_main]

use libfuzzer_sys::fuzz_target;
use swarm_tape::event::overlap;
use swarm_tape::{Reel, Stage, Swarm};

fn apart(swarm: &Swarm) {
    let live: Vec<_> = swarm.seats().filter(|seat| seat.stage().live()).collect();
    for (at, seat) in live.iter().enumerate() {
        for other in &live[..at] {
            let shared = seat
                .owns()
                .iter()
                .any(|mine| other.owns().iter().any(|theirs| overlap(mine, theirs)));
            assert!(!shared);
        }
    }
}

fn invariants(swarm: &Swarm) {
    assert!(!swarm.digest().is_empty());
    for seat in swarm.seats() {
        if seat.run().is_some() {
            for after in seat.after() {
                assert_eq!(
                    swarm.seat(after).map(|seat| seat.stage()),
                    Some(Stage::Done)
                );
            }
        }
    }
    apart(swarm);
}

fuzz_target!(|data: &[u8]| {
    let reel = Reel::from_bytes(data);
    let mut swarm = Swarm::Empty;
    invariants(&swarm);
    for row in reel.rows() {
        if let Some(line) = row.line.as_ref() {
            let before = swarm.clone();
            if swarm.apply(line).is_err() {
                assert_eq!(swarm, before);
            }
            invariants(&swarm);
        }
    }
});
