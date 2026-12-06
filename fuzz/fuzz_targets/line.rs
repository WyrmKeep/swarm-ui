#![no_main]

use libfuzzer_sys::fuzz_target;
use swarm_tape::Line;

fuzz_target!(|data: &[u8]| {
    if let Some(line) = Line::parse(data) {
        let written = line.to_bytes();
        let again = Line::parse(&written).expect("a written line parses");
        assert_eq!(line, again);
    }
});
