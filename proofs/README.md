# Lean proofs of the tape fold

Core Lean 4.36.0 only: no Mathlib, no network. `lean-toolchain` pins it.

```
cd proofs
lake build                 # checks every proof, builds the `traces` executable
lake exe traces traces     # rewrites traces/000.trace .. 199.trace, byte for byte the same each run
grep -rn "sorry\|axiom\|native_decide" . --include=*.lean --exclude-dir=.lake    # prints nothing
```

## The model

`SwarmTape/Model.lean` follows `crates/tape/src/fold.rs` and `event.rs` rule by rule.

- `Swarm` is `empty | opened Open | closed Closed`; seats, lives (`Life`), endings (`Ended`), runs, plans, offers, profiles and picks are the Rust types.
- `Swarm.apply : Swarm → Line → Except Why Swarm`, with the same reasons (`Why`) and the same order of checks.
- `Swarm.step` keeps the old state when `apply` rejects. `fold lines = Swarm.empty.foldFrom lines`.
- `replan` is written as the Rust is: each plan seat takes the first old seat with its name (`takeNamed`, `reseat`), then the old seats that started and were not taken follow in their old order.
- `Swarm.entries s` lists `(seat name, Life)` for every seat. A settled seat of a closed swarm shows as `Life.ended how`. The theorems speak about entries.
- `SwarmTape/Digest.lean`: `Swarm.digest`, as in `digest.rs` and `RULES.md`.
- `SwarmTape/Json.lean`: `Line.json line index` prints `{"t":index,"by":"..","e":{..}}` in the serde shapes of `event.rs` (snake_case externally tagged `Event`; `Profile.tools` omitted for `none`; `Pick` as `{"profile":..}`; the fields that have a serde default and no effect are left out, required text fields get a fixed word).

## Theorems

All in namespace `Tape`. Every module is imported by `SwarmTape.lean`, so the build checks all of them. Each depends only on the standard axioms `propext`, `Classical.choice`, `Quot.sound` (checked with `#print axioms`).

| Invariant | Lean name | Says |
|---|---|---|
| I1, atomic | `Swarm.step_of_error` | a rejected line leaves the state as it was |
| I1 | `Swarm.step_of_ok` | an accepted line gives the state `apply` returned |
| I7, replay | `fold_append` | `fold (xs ++ ys) = (fold xs).foldFrom ys` |
| I7 | `fold_snoc`, `fold_take_succ`, `fold_prefix` | the state after `n` lines is the state after `n-1` lines stepped once, and depends on those `n` lines only |
| I2, closed is closed | `Swarm.closed_final`, `Swarm.closed_step`, `Swarm.closed_foldFrom` | every line is rejected by a closed swarm; no tape changes it |
| I2, ended is final | `Swarm.ended_final` | ended seat in `s`, `apply s line = ok s'` gives the same ended seat in `s'` (needs `s.Wf`) |
| I2 | `ended_final_fold` | the same for whole tapes, no hypothesis |
| I2, started never back | `Swarm.started_never_moved_back` | Spawning or Active seat in `s` is Spawning, Active or ended in `s'` and its run has the same profile (needs `s.Wf`) |
| I2 | `started_kept_fold` | started seats stay started with the same profile over any tape extension |
| I2 | `Swarm.entries_unique` | in a well formed swarm a name has one entry, so "the same seat" is meant |
| I2 | `ended_final_needs_unique_names` | why `Wf` is a hypothesis: a state with two seats of one name loses an ended seat to `confirm` |
| I3, consent | `consent` | a seat with a run of profile `p` after `fold tape`: the tape has an accepted line by the user that is a `confirm` mapping the seat to `p` |
| I3 | `consent_latest` | stronger, and the wording of `RULES.md`: that confirm is the latest accepted one naming the seat |
| I3 | `consent_entries`, `consent_cast` | the same for a Cast seat and for any life with a profile |
| I4, homes | `homes` | for every tape: seat names unique, thread ids unique, every seat's thread among the threads (`Swarm.Wf`) |
| I4 | `Plan.fault_none` | what a well formed plan gives |
| I5, no live in closed | `closed_stage`, `closed_no_live`, `closed_fold_no_live` | every settled seat has stage done, failed or cancelled; the planned, cast, spawning and active counts are 0 |
| I6, conservation | `conservation`, `conservation_fold` | the seven stage counts add up to the number of seats |

Supporting: `Swarm.apply_ok` (one step of `apply` keeps `Wf`, keeps started seats, and only a user `confirm` creates a profile), `Open.replan_wf`, `Open.confirm_ok`, `latest_confirm_entries`.
`SwarmTape/Sanity.lean` shows by kernel evaluation that a tape can reach an active seat and close it, so the statements are not vacuous.

### Gaps and strengthenings

- `ended_final` and `started_never_moved_back` need unique seat names in `s`. That is false for arbitrary states, because the effect of `confirm` rewrites every seat of that name while its check looks at the first (`ended_final_needs_unique_names`). Every state reachable from `Empty` has unique names (`homes`), so the tape theorems hold with no hypothesis.
- `consent` is proved in two forms, the asked one and the "latest accepted confirm" of `RULES.md`.
- I5 is a statement about types (`Closed.seats` is a list of `Settled`, and `Settled.how` is an `Ended`); `closed_stage` says it through the `stage` function.

## What the model leaves out, and why that is sound

No acceptance test and no digest field reads any of these, so an accepted or rejected verdict and the digest are the same with or without them:

- Clocks: `t`, `at`, `opened`, `heard`, `led`, `closed`, `Run.at`, `seen`. The Rust only takes maxima of them. The printer uses the line's index for `t`.
- Free text: goal line, thread title and goal, seat task, profile `model` and `about`, `Run.model`, `doing`, note text, post body, `summary`, `error`, `reason`, `outcome`, pick `why`.
- The goal title is kept as a flag `titled` (non blank), its only use. A thread is kept as its id.
- Names are limited to ASCII by `named`, so the 32 bytes of Rust and the 32 characters of Lean agree.

Two approximations to know:

- `said` and `posts` are `Nat`; the Rust has `u32`, which would take 4 billion lines to overflow.
- `confirm.cast` and `offer.picks` are association lists; the Rust has `BTreeMap`. Keys are unique and sorted in the generated tapes. The reason in `Why` for a line with several faults can differ in order from the Rust; the verdict does not.

Outside this folder: the dispatcher and reaper (I9, I10, I11), torn lines (I8, I12) and the omp spawn gate are not modelled here.

## Traces

`lake exe traces <dir>` writes 200 files of 80 lines each, in the format of `RULES.md`: a tape line, then `+ <digest>` or `- <digest>`, the digest of the state after the line. The generator is a pure function of the file number (splitmix64), so reruns are identical. It uses seats `a b c`, threads `x y`, profiles `p` (every tool), `q` (`edit`, `read`), `r` (`read` only; sometimes `[]`), the actors `user`, `coordinator`, `a`, `b`, `c` and an unknown seat `ghost`, and steers by the current state so that most traces reach running seats; about a third close.
