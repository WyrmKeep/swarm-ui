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
| `cargo test --workspace` | The fold's rules, replay at every line, the Lean traces against the Rust fold, and the breaker test |
| `bun test omp` | The lines the omp extension writes are the lines the fold reads |
| `lake build`, `lake exe traces` | The Lean proofs, and that the committed traces are what the model generates |
| `spec/check.sh` | TLC on every configuration; the honest model passes and the naive dispatcher fails |

`SWARM_CHECK=code ./check.sh` skips the last two rows when you have no Lean or Java at hand. CI runs them anyway.

## Rules for code

- No comments. If a line needs explaining, rename it or split it until it does not. Explanations belong in Markdown.
- No unnamed numbers. A constant has a name, and a size or colour in the panel comes from a Tern token.
- A change to the fold changes four things together: `crates/tape/src/fold.rs`, `spec/RULES.md`, `proofs/SwarmTape/Model.lean` and `spec/Swarm.tla`. Regenerate the traces with `cd proofs && lake exe traces traces`.
- The robot is built, never edited: change `robot/build.py`, run `blender -b --factory-startup -P robot/build.py`, then `python3 robot/sheet.py`.

## Tools

Rust 1.100.1 (pinned in `rust-toolchain.toml`), Bun, Lean 4.36 through elan, Java with `tla2tools.jar` (`TLA2TOOLS=/path/to/tla2tools.jar`), Blender 5.2 for the robot, and Tern to see the panel.
