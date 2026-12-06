# TLA+ model of the swarm tape

`Swarm.tla` models the tape, the fold of `crates/tape/src/fold.rs`, and the processes around it. TLC checks it. `SwarmNaive.tla` swaps in a dispatcher that does not claim first, and TLC finds the bug.

## What is modelled

- **The tape**: `tape`, a sequence of lines `[by, e]`. Any actor may write any event kind: `plan`, `offer`, `confirm`, `spawn`, `note`, `post`, `done`, `fail`, `cancel`, `close`.
- **The fold**: `swarm` is `Empty`, `Open` or `Closed`. `Apply` is the transition table of `RULES.md`; it returns `Nil` for a rejected line. `swarm` changes only through `Write`, which appends a line and applies it in one step. This includes replan (`Strands`, unstarted seats dropped, a cast reverted to Planned when its profile is no longer offered or no longer covers the new need), offer, confirm, spawn, note, post, done, fail, cancel, close.
- **The adversary**: `Adversary` appends any line of `FullLines` (every actor times every event). It is written as "any accepted line" plus "one rejected line". Every rejected line leaves all state except the tape unchanged, so one stands for all. `SwarmFull` runs the literal form (`FullAlphabet = TRUE`) and reaches the same number of states as the split form.
- **Honest writers**: the coordinator (`CoordinatorWrites`, `CoordinatorClose`) and the user (`UserWrites`) append only lines the fold accepts. With the adversary on they add nothing, because the adversary can write the same lines, so they are switched off there (`~AdversaryOn`). `CoordinatorClose` stays on, so the property about it can name the step.
- **Dispatchers**: while the swarm is Open, `Claim` appends a `spawn` for any seat and profile, as a dispatcher with a stale view would, and records whether the fold accepted that very line. `Verify` starts the worker process only if it did. `Forget` models a dispatcher that dies in between.
- **Workers**: each seat's process, while `running[s] > 0`, writes notes and posts, writes `done` or `fail` and exits, or crashes without writing anything.
- **Reaper**: `Reap(s)` stops the process of a seat the fold shows ended, or of every seat once the swarm is Closed.
- **Real processes**: `running[s]` counts live processes, `starts[s]` counts every process ever started. Both are separate from the tape.
- **History variables**: `lastConfirm[s]` is the profile of the latest accepted `confirm` naming `s`. `spawns[s]` counts accepted `spawn` lines for `s`. `coordinatorClosed` is set by `CoordinatorClose`.

## What is abstracted

- Text, clocks (`t`, `heard`, `led`, `seen`), tasks, models, summaries, `posts`, `said`, `doing`, the closed `outcome`.
- A plan fault other than "a seat names a thread the plan lacks" (no title, bad or reserved name, duplicate ids) is one event, `badplan`, which the fold always rejects. Duplicate names cannot be written in this encoding.
- A seat's `needs` set is one element of `Needs`. `Covers` is the set of `{profile, need}` pairs that cover. The fold only asks whether a profile covers a seat, so any covering predicate fits.
- A seat's stored `pick` is not stored. No guard reads it. Offer validity (every pick names an existing seat and an offered profile that covers it) is checked.
- The tape is whole lines. Torn lines (I8) and reader restart (I12) are not modelled.
- The `by` field is not authenticated. The adversary can write `by: user`. Consent means "an accepted `confirm` line with `by = user`".

## How the state space is kept finite

TLC's `VIEW ViewVars` leaves `tape` out of the state fingerprint. No action reads `tape`; it grows without bound but does not change what can happen next. So the model needs no length bound and no state constraint. Everything else is finite.

`Replay` (the incremental `swarm` equals the fold of the whole `tape`) and the action properties that look at `Last(tape')` are the only checks that read the tape. TLC evaluates action properties on every transition it generates, and `Replay` on the first state found for each view.

The safety configurations use `SYMMETRY` over seats, dispatchers and threads. The liveness ones do not. State counts under symmetry vary by a couple of hundred from run to run.

## Constants

| config | Seats | Profiles | Threads | Needs | Covers | Dispatchers | Adversary |
|---|---|---|---|---|---|---|---|
| `Swarm`, `SwarmNaive`, `SwarmLive` | a b | p q | x | basic extra | p: both, q: basic | d1 d2 (`SwarmLive`: d1) | on |
| `SwarmThreads` | a b | p q | x y | basic extra | p: both, q: basic | d1 | on |
| `SwarmLiveClose` | a b | p | x | basic extra | p: both | d1 | on |
| `SwarmQuiet`, `SwarmStrict` | a b | p q | x | basic extra | p: both, q: basic | d1 d2 | off |
| `SwarmNaiveStale` | a b | p q | x | basic extra | p: both, q: basic | d1 | on |
| `SwarmReduced`, `SwarmFull` | a b | p | x y | basic extra | p: basic | d1 | on |

`SwarmLive` and `SwarmReapCancelled` are the same model with `ReaperStopsAllEnded` `TRUE` and `FALSE`.

## Properties

| property | kind | covers | checked in |
|---|---|---|---|
| `TypeOK`, `TagShape` | invariant | shapes | all |
| `Replay`, `OnlyTheTableMoves`, `ProcessesNeverTouchTheFold` | invariant, action | I1, I7: the table is the only way the state changes | `Swarm`, `SwarmThreads`, `SwarmQuiet` |
| `LifeOnlyMovesForward`, `EndedStaysEnded`, `StartedSeatsNeverLeave` | action | I2: moves follow the diagram, Ended never changes, only an unstarted Cast goes back (by a plan) | same |
| `Consent`, `ConfirmsOnlyByUser`, `SpawnsOnlyByCoordinator` | invariant, action | I3: a seat with a run has the profile of the latest accepted `confirm` by the user | same |
| `Homes` | invariant | I4 | same |
| `ClosedHasNoLiveSeat` | invariant | I5 | same |
| `Conservation`, `SeatCountsConserved` | invariant, action | I6: the seven counts add up; seats change only by a plan; ended seats only grow | same |
| `OneAcceptedSpawnPerSeat`, `SpawnCountMatchesRuns` | invariant | the fold accepts one `spawn` per seat | same |
| `AtMostOneProcessPerSeat` | invariant | I9 | same |
| `ProcessBackedBySpawn` | invariant | a process runs only for a seat whose `spawn` the fold accepted, one start per accepted spawn | same |
| `EndedSeatProcessStops` | liveness | I10: a process whose seat is ended, or whose swarm is closed, is stopped | `SwarmLive` |
| `ClosedSwarmGoesQuiet` | liveness | after Closed, every process stops for good | `SwarmLive` |
| `CoordinatorCloseGoesQuiet` | liveness | if the coordinator closes, the swarm is Closed and every process stops | `SwarmLive` |
| `OpenSwarmEventuallyCloses`, `OpenSwarmGoesQuiet` | liveness | with `WF(CoordinatorClose)`, an open swarm closes and its processes stop | `SwarmLiveClose` |
| no deadlock | TLC deadlock check | I11 | `SwarmQuiet` |

Fairness (`Spec`): weak fairness of `Reap(s)` for each seat, nothing else. Workers may run forever, the adversary may write forever, a dispatcher may stall. `FairCloseSpec` adds weak fairness of `CoordinatorClose`.

**Deadlock.** `Finished == Quiescent /\ UNCHANGED vars` is a disjunct of `Next`. The final state, `Quiescent`, is: swarm Closed, no process running, every dispatcher idle. TLC's deadlock check stays on (no `-deadlock` flag), so any other state without a successor is reported. With the adversary on, a line can always be appended, so the check bites only with it off: `SwarmQuiet` has only the honest writers, who write accepted lines only. `SwarmStrict` is the same model without `Finished`; TLC reports `Deadlock reached` at the closed quiet state, which shows the check is live.

## Results

`bash spec/check.sh` on this machine (32 cores):

| config | outcome | distinct states | time |
|---|---|---|---|
| `Swarm` | no error | 231,453 | 18 s |
| `SwarmThreads` | no error | 209,197 | 28 s |
| `SwarmLive` | no error | 144,505 | 26 s |
| `SwarmLiveClose` | no error | 20,401 | 7 s |
| `SwarmQuiet` | no error, no deadlock | 114,037 | 9 s |
| `SwarmReduced` | no error | 11,045 | 4 s |
| `SwarmFull` | no error, same 11,045 | 11,045 | 8 s |
| `SwarmStrict` | deadlock, exit 11 (control) | 319 | 1 s |
| `SwarmReapCancelled` | liveness violated, exit 13 (control) | 34,535 | 5 s |
| `SwarmNaive` | `AtMostOneProcessPerSeat` violated, exit 12 | 14,413 | 2 s |
| `SwarmNaiveStale` | `ProcessBackedBySpawn` violated, exit 12 | 3,048 | 1 s |

Total 109 s.

`bash spec/mutants.sh` copies `Swarm.tla`, breaks one rule with `sed`, and checks that TLC reports the property that should catch it. All 12 mutants are caught in 23 s (spawn with a profile other than the confirmed one, spawn accepted twice, close that leaves live seats, close that settles ended seats, replan that drops started seats, confirm of a started seat, note that revives an ended seat, confirm by anyone, a dispatcher that ignores the verdict, an idle reaper, an unfair reaper).

## Why claim-then-verify: the naive dispatcher

`SwarmNaive.tla`: `Check` reads the fold and notes a seat that is Cast with profile `p`. `Act`, at any later time, appends `spawn`, starts the worker, and ignores the verdict. Both steps are generous to the naive side: the append and the start are one step.

Two dispatchers (`SwarmNaive`, 8 states):

1. `plan`, `offer`, `confirm` (user: `b` on `p`). The fold shows `b` Cast.
2. `d1` checks, then `d2` checks. Both see `b` Cast.
3. `d1` acts: the `spawn` is accepted, process 1 starts.
4. `d2` acts: the `spawn` is rejected (`b` is Spawning), process 2 starts anyway.

`starts[b] = 2` while `spawns[b] = 1`: I9 fails.

One dispatcher (`SwarmNaiveStale`, 7 states): `plan`, `offer`, `confirm`, `d1` checks, the user writes `close`, `d1` acts. The `spawn` is rejected (the swarm is Closed) and the worker starts: a running process for a seat that never ran, in a closed swarm.

The honest dispatcher meets both. The rejected claim is seen, and nothing starts.

## Where `RULES.md` and the code differ

1. **Reaper scope.** `RULES.md` says the reaper stops the process of every seat shown *Cancelled*, and of every seat when Closed. I10 and this model need *Ended*. `SwarmReapCancelled` has the reaper stop only Cancelled: TLC finds a process whose seat was ended by a `fail` line (a forged or racing line from the seat) and which is never stopped. Closed swarms are still reaped. `RULES.md` should say Ended.
2. **Consent wording.** `RULES.md`, "What follows from the rules", item 3, says "a seat is started only if the latest accepted `confirm` naming it gave the profile its run carries". `started` includes Ended, and a seat cancelled before it ever ran is Ended with no run and no `confirm`. The sentence holds for seats that have a run, which is what `Consent` checks.
3. **Replan wording.** `RULES.md`: "if its cast profile or its pick no longer covers them, the cast returns to Planned and the pick is dropped". The code does the two independently: the pick is dropped when the pick no longer covers; the cast returns to Planned only when the cast profile no longer covers. The model follows the code.
4. **A dangling cast.** `offer` replaces `profiles` without looking at casts. A seat can stay Cast on a profile that the current offer no longer lists, and `spawn` still accepts it. A later replan then returns it to Planned, because `covers` looks the profile up in the current offer. `RULES.md` does not say this. The model follows the code.

## Commands

```
bash spec/check.sh
bash spec/mutants.sh
```

One configuration, for example the main one:

```
java -XX:+UseParallelGC -cp ~/.local/share/tla2tools/tla2tools.jar tlc2.TLC -workers auto \
    -metadir /tmp/tlc-swarm/Swarm -config spec/Swarm.cfg spec/Swarm.tla
```

`SwarmNaive.cfg` and `SwarmNaiveStale.cfg` take `spec/SwarmNaive.tla` as the module. Exit codes: 0 no error, 11 deadlock, 12 invariant violated, 13 property violated (action or temporal). `-workers 1` gives the same counterexamples every time.
