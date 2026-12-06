use std::fs;
use std::path::{Path, PathBuf};

use swarm_tape::chaos::Chaos;

const SEED_VALUES: [u64; 4] = [3, 17, 91, 400];
const TAPE_LINES: usize = 48;
const LINE_STRIDE: usize = 12;
const TAPE_TARGETS: [&str; 2] = ["reel", "fold"];

fn write(path: PathBuf, bytes: &[u8]) {
    fs::write(path, bytes).expect("write seed");
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus");
    for target in TAPE_TARGETS {
        fs::create_dir_all(root.join(target)).expect("create corpus");
    }
    fs::create_dir_all(root.join("line")).expect("create corpus");
    for (index, seed) in SEED_VALUES.into_iter().enumerate() {
        let tape = Chaos::new(seed).tape(TAPE_LINES);
        let mut bytes = Vec::new();
        for line in &tape {
            line.write(&mut bytes);
        }
        for target in TAPE_TARGETS {
            write(root.join(target).join(format!("seed-{index}")), &bytes);
        }
        for (at, line) in tape.iter().enumerate().step_by(LINE_STRIDE) {
            write(
                root.join("line").join(format!("seed-{index}-{at}")),
                &line.to_bytes(),
            );
        }
    }
}
