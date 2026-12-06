# Fuzzing and mutation testing

Run these commands from the repository root.

## Seed corpus

The seed corpus is generated from `swarm_tape::chaos::Chaos`.
Do not write it by hand.
Regenerate it with:

```sh
cargo +nightly run --manifest-path fuzz/Cargo.toml --example seeds
```

This writes four tape seeds for `reel` and `fold`.

It also writes representative lines from those tapes as seeds for `line`.

## Fuzzing

Build the targets:

```sh
cargo +nightly fuzz build
```

Run each target for five minutes:

```sh
cargo +nightly fuzz run reel -- -max_total_time=300
cargo +nightly fuzz run line -- -max_total_time=300
cargo +nightly fuzz run fold -- -max_total_time=300
```

`reel` feeds the input whole and in data-derived variable-size chunks.
Both ways must give the same rows and the same final state.
It also checks the rejected-row count and checks `Reel::at` for every row prefix.

`line` parses the input as a `Line`.
If it parses, writing the line and parsing it back must give an equal line.

`fold` reads the input as a tape.
A rejected line must leave the state unchanged.
It computes the digest of every state.
It checks that no two live seats own overlapping paths.
It also checks that every seat with a run waits only on Done seats.

## Fuzz results

These runs used the seed corpus above.
Each target's libFuzzer run reported 301 seconds.

| Target | Executions | Crashes |
|---|---:|---:|
| `reel` | 144,839 | 0 |
| `line` | 8,595,160 | 0 |
| `fold` | 328,548 | 0 |

No crashing input was found, so there was nothing to minimise or keep.

## Mutation testing

Run:

```sh
cargo mutants -p swarm-tape
```

The configuration in `.cargo/mutants.toml` excludes `chaos.rs`, because it is a test generator.
It excludes `fmt::Display` mutations, because they only reword display text.
It runs the `fold` and `mutants` integration tests.
The `traces` test stays out of the mutation baseline because it is red until the Lean work is merged.

The first run tested 421 mutants: 378 caught, 11 missed, 30 unviable, and 2 timeouts.
The surviving mutants were retested after `crates/tape/tests/mutants.rs` was strengthened: 10 more were caught, 1 remained missed, and the same 2 timed out.
The combined result is 388 caught, 1 missed, 30 unviable, and 2 timeouts.

The missed mutant is:

- `crates/tape/src/view.rs:396:39: replace > with >= in Swarm::rolls`. A user cannot notice this change. `tally.done > 0` already implies `tally.seats > 0`, so the first comparison is redundant in the full condition.

The two timeouts are in `fits` in `crates/tape/src/fold.rs`.
Both break the loop exit and hang instead of returning.
A hang is user-visible, but the test run already rejects it by timing out.
They are reported separately from missed mutants.

The 30 unviable mutants do not build.
Most insert a default value for a type that has no `Default` implementation.
