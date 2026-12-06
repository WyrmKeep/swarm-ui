use std::collections::BTreeMap;
use std::path::PathBuf;

use swarm_tape::{Profile, Typical};

use crate::store;

pub const PAST_TAPES: usize = 200;

fn costs(tapes: &[PathBuf]) -> BTreeMap<String, Vec<u64>> {
    let mut costs: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for tape in tapes {
        let Ok(reel) = store::load(tape) else {
            continue;
        };
        for seat in reel.live().seats() {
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
