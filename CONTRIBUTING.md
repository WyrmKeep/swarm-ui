# Contributing

## How a change lands

1. Branch from `main`. Name the branch for what it does: `fix/torn-line-salvage`, `feat/board-search`.
2. Run `./check.sh`. It must pass before you push.
3. Open a pull request against `main`. Say what changed and how you checked it.
4. Three checks run on every pull request: `code`, `proofs` and `model`. All three must be green at the head commit.
5. Merge with a merge commit once the checks are green. Nobody pushes to `main` directly.

## What `./check.sh` runs

| Step | Proves |
|---|---|
| `scripts/comments.py` | No comment in any code, spec or config file |
| `cargo fmt --check`, `cargo clippy -D warnings` | Formatting and lints |
| `cargo test --workspace` | The fold's rules, replay at every line, the Lean traces against the Rust fold, the tests that kill the fold's mutants, the breaker test, and every CLI command |
| `bun test omp` | The lines the omp extension writes are the lines the fold reads; the guards, the brief, the broker and the jail. The jail tests that need `bwrap` say so and skip where it cannot run |
| `eval/verify.py` | Every eval task's hidden tests fail on its starting files and pass on its reference solution |
| `lake build`, `lake exe traces` | The Lean proofs, and that the committed traces are what the model generates |
| `spec/check.sh` | TLC on every configuration; the honest model passes and the naive dispatcher fails; a real run's tape and ops log fit the model |

`SWARM_CHECK=code ./check.sh` skips the last two rows when you have no Lean or Java at hand. CI runs them anyway.

## What it does not run

These take minutes to hours, or cost money. Run them when you touch what they cover.

| Command | When |
|---|---|
| `bash spec/mutants.sh` | You changed `spec/Swarm.tla`: each rule broken on purpose must still be caught |
| `cargo mutants -p swarm-tape` | You changed the fold or its tests. One mutant is known to survive; `fuzz/README.md` says which and why |
| `cargo +nightly fuzz run reel` (and `line`, `fold`) | You changed how bytes become lines, or a rule of the fold |
| `python3 eval/run.py --model MODEL` | You changed the skill, the extension or the plan format, and want to know whether swarms got better. It spends real money; read `eval/README.md` first |
| `bash spec/trace.sh TAPE OPS` | You have a real run with `SWARM_OPS` set and want to know it fits the model |

## Rules for code

- No comments. If a line needs explaining, rename it or split it until it does not. Explanations belong in Markdown.
- No unnamed numbers. A constant has a name, and a size or colour in the panel comes from a Tern token.
- A change to the fold changes four things together: `crates/tape/src/fold.rs`, `spec/RULES.md`, `proofs/SwarmTape/Model.lean` and `spec/Swarm.tla`. Regenerate the traces with `cd proofs && lake exe traces traces`.
- A change to a line the extension writes changes `omp/lines.ts`, `omp/sample.ts` and the fixture: run `bun omp/fixture.ts` and commit `omp/lines.fixture.jsonl`.
- The robot is built, never edited: change `robot/build.py`, run `blender -b --factory-startup -P robot/build.py`, then `python3 robot/sheet.py`.
- Nothing private goes in a committed tape. A real tape's `offer` line lists every agent profile on the machine with its description: cut it down before you commit it, as `spec/TLA.md` describes.

## Tools

Rust 1.100.1 (pinned in `rust-toolchain.toml`), Bun, Python 3, Node 20 or later for the eval tasks, Lean 4.36 through elan, Java with `tla2tools.jar` (`TLA2TOOLS=/path/to/tla2tools.jar`), Blender 5.2 for the robot, and Tern to see the panel. For the optional runs: a nightly Rust with `cargo-fuzz`, `cargo-mutants`, and `bwrap` for the jail.
