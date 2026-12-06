use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use swarm_tape::{Line, Profile, Swarm, Typical};

use crate::store;

pub const PAST_TAPES: usize = 200;

fn folded(tape: &Path) -> Option<Swarm> {
    let mut swarm = Swarm::Empty;
    for row in BufReader::new(File::open(tape).ok()?).split(b'\n') {
        if let Some(line) = row.ok().as_deref().and_then(Line::parse) {
            let _ = swarm.apply(&line);
        }
    }
    Some(swarm)
}

fn costs(tapes: &[PathBuf]) -> BTreeMap<String, Vec<u64>> {
    let mut costs: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for swarm in tapes.iter().filter_map(|tape| folded(tape)) {
        for seat in swarm.seats() {
            if seat.ended().is_some()
                && let Some(run) = seat.run()
                && seat.usage().micros > 0
            {
                costs
                    .entry(run.profile.clone())
                    .or_default()
                    .push(seat.usage().micros);
            }
        }
    }
    costs
}

fn median(costs: &mut [u64]) -> u64 {
    costs.sort_unstable();
    let middle = costs.len() / 2;
    if costs.len() % 2 == 1 {
        costs[middle]
    } else {
        costs[middle - 1].midpoint(costs[middle])
    }
}

pub fn fill(profiles: &mut [Profile]) {
    if profiles.iter().all(|profile| profile.typical.is_some()) {
        return;
    }
    let mut past = costs(&store::recent(PAST_TAPES));
    for profile in profiles
        .iter_mut()
        .filter(|profile| profile.typical.is_none())
    {
        profile.typical = past.get_mut(&profile.name).map(|costs| Typical {
            micros: median(costs),
            seats: u32::try_from(costs.len()).unwrap_or(u32::MAX),
        });
    }
}
