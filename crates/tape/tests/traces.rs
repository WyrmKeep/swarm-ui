use std::fs;
use std::path::PathBuf;

use swarm_tape::{Actor, Checked, Event, Line, Swarm, Usage};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_rust_fold_agrees_with_the_lean_fold_on_every_line() {
    let mut files: Vec<PathBuf> = fs::read_dir(root().join("proofs/traces"))
        .expect("proofs/traces")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "trace"))
        .collect();
    files.sort();
    assert!(files.len() >= 200, "{} traces", files.len());
    let (mut accepted, mut rejected) = (0, 0);
    for file in files {
        let text = fs::read_to_string(&file).expect("trace");
        let mut swarm = Swarm::Empty;
        let mut rows = text.lines();
        while let (Some(tape), Some(verdict)) = (rows.next(), rows.next()) {
            let line = Line::parse(tape.as_bytes())
                .unwrap_or_else(|| panic!("{}: unparsable {tape}", file.display()));
            let sign = if swarm.apply(&line).is_ok() {
                accepted += 1;
                '+'
            } else {
                rejected += 1;
                '-'
            };
            assert_eq!(
                format!("{sign} {}", swarm.digest()),
                verdict,
                "{} after {tape}",
                file.display()
            );
        }
    }
    assert!(
        accepted > 4_000 && rejected > 2_000,
        "{accepted} {rejected}"
    );
}

#[test]
fn lines_written_by_the_omp_extension_parse() {
    let text = fs::read_to_string(root().join("omp/lines.fixture.jsonl")).expect("fixture");
    let lines: Vec<Line> = text
        .lines()
        .map(|row| Line::parse(row.as_bytes()).unwrap_or_else(|| panic!("unparsable {row}")))
        .collect();
    assert_eq!(lines.len(), 10);
    assert!(text.lines().all(|row| row.starts_with("{\"t\":")));
    assert!(
        lines
            .iter()
            .any(|line| matches!(&line.e, Event::Note { tool: Some(tool), .. } if tool == "edit"))
    );
    let lexer = Usage {
        input: 1200,
        output: 300,
        cache_read: 800,
        cache_write: 150,
        micros: 4100,
    };
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Note { tool: Some(tool), usage: Some(usage), .. }
            if tool == "bash" && *usage == lexer)
    }));
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Done { check: None, usage: Some(usage), .. } if *usage == lexer)
    }));
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Done { check: Some(check), usage: Some(usage), .. }
            if *check == Checked { exit: 0, ms: 812 } && usage.micros == 17_250)
    }));
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Fail { usage: Some(usage), .. } if usage.micros == 600)
    }));
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Decide { key, text }
            if line.by == Actor::Coordinator && key == "token-span" && !text.is_empty())
    }));
    assert!(lines.iter().any(|line| {
        matches!(&line.e, Event::Note { usage: Some(usage), .. }
            if line.by == Actor::Coordinator && usage.micros == 52_000)
    }));
    for line in &lines {
        assert_eq!(
            line.to_bytes(),
            format!("{}\n", serde_json::to_string(line).expect("json")).into_bytes()
        );
    }
}
