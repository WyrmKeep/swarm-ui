# TLA+ model of the swarm tape

`Swarm.tla` models the tape, the fold of `crates/tape/src/fold.rs`, and the processes around it. TLC checks it. `SwarmNaive.tla` swaps in a dispatcher that does not claim first, and TLC finds the bug. `SwarmTrace.tla` checks that a real run, a tape plus a log of what the dispatcher and the reaper did, is a behaviour of the model.

## What is modelled

- **The tape**: `tape`, a sequence of lines `[by, e]`. Any actor may write any event kind: `plan`, `offer`, `confirm`, `spawn`, `note`, `post`, `decide`, `done`, `fail`, `cancel`, `close`.
- **The fold**: `swarm` is `Empty`, `Open` or `Closed`. `Apply` is the transition table of `RULES.md`; it returns `Nil` for a rejected line. `swarm` changes only through `Write`, which appends a line and applies it in one step. This includes replan (`Strands`, unstarted seats dropped, a cast reverted to Planned when its profile is no longer offered or no longer covers the new need), offer, confirm, spawn, note, post, decide, done, fail, cancel, close.
- **A seat** has `thread`, `need`, `after` (a set of seats), `owns` (a set of paths), `check` (a boolean: the seat has a check command), `usage` (what it has spent) and `life`. A started seat keeps `need`, `after`, `owns` and `check` through every replan; only its thread moves.
- **Seats fit together**: a plan, the first or a replan, is accepted only if the seats that result pass three checks. `KnownAfter`: every `after` names a seat. `NoLoops`: no seat waits for itself, directly or through others. `NoCollisions`: of two seats that have not ended and whose `owns` sets share an element, one names the other in its `after`.
- **Spawn** is accepted only when the seat is Cast with exactly that profile, every seat in its `after` is Done, and the swarm is not broke.
- **Done** carries `proved`, whether a passing check came with the line. A seat with a check can only be Done with `proved`. The Done life records it.
- **Usage and budget**: `note`, `done` and `fail` by a seat may carry a usage, which replaces the seat's. A `note` by the coordinator is always accepted; its usage replaces `lead`. `spent` is `lead` plus the usage of every seat. The swarm is `broke` when `budget` is not 0 and `spent` is at or over it. `confirm` may carry a budget, and may have an empty cast when it does.
- **Decisions**: `decide` is accepted when its key is good, its text is not blank, and a seat sender is live. The state keeps, per good key, who wrote the latest decision. A seat sender becomes Active.
- **The adversary**: `Adversary` appends any line of `FullLines` (every actor times every event). It is written as "any accepted line" plus "one rejected line". Every rejected line leaves all state except the tape unchanged, so one stands for all. `SwarmFull` runs the literal form (`FullAlphabet = TRUE`) and reaches the same number of states as the split form.
- **Honest writers**: the coordinator (`CoordinatorWrites`, `CoordinatorClose`) and the user (`UserWrites`) append only lines the fold accepts. With the adversary on they add nothing, because the adversary can write the same lines, so they are switched off there (`~AdversaryOn`). `CoordinatorClose` stays on, so the property about it can name the step.
- **Dispatchers**: while the swarm is Open, `Claim` appends a `spawn` for any seat and profile, as a dispatcher with a stale view would, and records whether the fold accepted that very line. `Verify` starts the worker process only if it did. `Forget` models a dispatcher that dies in between.
- **Workers**: each seat's process, while `running[s] > 0`, writes notes, posts and decisions, writes `done` or `fail` and exits, or crashes without writing anything.
- **Reaper**: `Reap(s)` stops the process of a seat the fold shows ended, or of every seat once the swarm is Closed.
- **Real processes**: `running[s]` counts live processes, `starts[s]` counts every process ever started. Both are separate from the tape.
- **History variables**: `lastConfirm[s]` is the profile of the latest accepted `confirm` naming `s`. `spawns[s]` counts accepted `spawn` lines for `s`. `coordinatorClosed` is set by `CoordinatorClose`.

## What is abstracted

- Text, clocks (`t`, `heard`, `led`, `seen`), tasks, models, summaries, `posts`, `said`, `doing`, the closed `outcome`, the `typical` field of a profile.
- A plan fault other than "a seat names a thread the plan lacks" (no title, bad or reserved name, duplicate ids, a path of the wrong form) is one event, `badplan`, which the fold always rejects. Duplicate names cannot be written in this encoding.
- A seat's `needs` set is one element of `Needs`. `Covers` is the set of `{profile, need}` pairs that cover. The fold only asks whether a profile covers a seat, so any covering predicate fits.
- A seat's stored `pick` is not stored. No guard reads it. Offer validity (every pick names an existing seat and an offered profile that covers it) is checked.
- Paths. A path is an element of `Paths`, and two seats collide when their `owns` sets share an element. The fold's overlap is a prefix relation, which is not an equivalence, so a real tape is encoded with one element per path and one per overlapping pair (`trace.py` does this). The encoding is exact: two seats share an element if and only if some path of one overlaps some path of the other.
- A check is a boolean on the seat, and its result is the boolean `proved`. The exit code and the time of the check are not kept. A `check` that carries a failing exit is the same as no `check`.
- Usage is only `micros`; the token counts are not read by any rule. A usage is a number from `Costs`, or absent. A budget is a number from `Budgets`, where 0 lifts the limit, or absent. Both domains are tiny in the configurations (`Costs = {1, 2}`, `Budgets = {0, 1, 2}`).
- A decision keeps its key and its author, not its text. A key is good (an element of `Keys`) or bad (`Nil`); a text is blank or real.
- The tape is whole lines. Torn lines (I8) and reader restart (I12) are not modelled.
- The `by` field is not authenticated. The adversary can write `by: user`. Consent means "an accepted `confirm` line with `by = user`".

## How the state space is kept finite

TLC's `VIEW ViewVars` leaves `tape` out of the state fingerprint. No action reads `tape`; it grows without bound but does not change what can happen next. So the model needs no length bound and no state constraint. Everything else is finite.

`Replay` (the incremental `swarm` equals the fold of the whole `tape`) and the action properties that look at `Last(tape')` are the only checks that read the tape. TLC evaluates action properties on every transition it generates, and `Replay` on the first state found for each view.

The new rules add one switch per feature, and a feature multiplies the lines the adversary can write. In `SwarmOrder` a seat has 9 possible plan entries (none, or one of 4 `after` sets times 2 `owns` sets), where a seat with the features off has 2, so a plan of two seats has 81 variants instead of 4. So each new configuration turns on the features it needs and no more, and the older ones keep them off (`Paths = {}`, `OrderingOn = FALSE`, `ChecksOn = FALSE`, `Costs = {}`, `Budgets = {}`, `Keys = {}`). With those values the model is the one the older configurations checked before: `SwarmLive` and `SwarmLiveClose`, which use no symmetry, reach exactly the state counts they had before, 144,505 and 20,401. Turning checks on in `Swarm` gives 1.05 million states and 4 minutes; two ordered seats with checks and paths, 80 thousand states and 2 minutes; everything on together, over 5 minutes (each measured on a busy machine).

The safety configurations use `SYMMETRY` over seats, dispatchers, threads, paths and keys. The liveness ones do not. State counts under symmetry vary by a couple of hundred from run to run.

## Constants

| config | Seats | Profiles | Threads | Needs | Covers | Dispatchers | Adversary |
|---|---|---|---|---|---|---|---|
| `Swarm`, `SwarmNaive`, `SwarmLive` | a b | p q | x | basic extra | p: both, q: basic | d1 d2 (`SwarmLive`: d1) | on |
| `SwarmThreads` | a b | p q | x y | basic extra | p: both, q: basic | d1 | on |
| `SwarmLiveClose` | a b | p | x | basic extra | p: both | d1 | on |
| `SwarmQuiet`, `SwarmStrict` | a b | p q | x | basic extra | p: both, q: basic | d1 d2 | off |
| `SwarmNaiveStale` | a b | p q | x | basic extra | p: both, q: basic | d1 | on |
| `SwarmReduced`, `SwarmFull` | a b | p | x y | basic extra | p: basic | d1 | on |
| `SwarmOrder`, `SwarmProof` | a b | p | x | basic | p: basic | d1 d2 | on |
| `SwarmBudget` | a b | p | x | basic | p: basic | d1 | on |

`SwarmLive` and `SwarmReapCancelled` are the same model with `ReaperStopsAllEnded` `TRUE` and `FALSE`.

The features, per configuration:

| config | `Paths` | `OrderingOn` | `ChecksOn` | `Costs` | `Budgets` | `Keys` |
|---|---|---|---|---|---|---|
| every configuration above that is not named below | none | `FALSE` | `FALSE` | none | none | none |
| `SwarmOrder` | m | `TRUE` | `FALSE` | none | none | none |
| `SwarmProof` | none | `FALSE` | `TRUE` | none | none | k |
| `SwarmBudget` | none | `FALSE` | `FALSE` | 1 2 | 0 1 2 | none |

`OrderingOn` lets a plan entry carry any `after`; off, it is always empty. `ChecksOn` lets a plan entry carry a check and a `done` line carry a passing one; off, neither does. A usage or a budget is only written when `Costs` or `Budgets` has a value. `Keys` is the set of good keys; with none, every `decide` is rejected.

## Properties

| property | kind | covers | checked in |
|---|---|---|---|
| `TypeOK`, `TagShape` | invariant | shapes | all |
| `Replay`, `OnlyTheTableMoves`, `ProcessesNeverTouchTheFold` | invariant, action | I1, I7: the table is the only way the state changes | every safety configuration |
| `LifeOnlyMovesForward`, `EndedStaysEnded`, `StartedSeatsNeverLeave` | action | I2: moves follow the diagram, Ended never changes, only an unstarted Cast goes back (by a plan) | same |
| `Consent`, `ConfirmsOnlyByUser`, `SpawnsOnlyByCoordinator` | invariant, action | I3: a seat with a run has the profile of the latest accepted `confirm` by the user | same |
| `Homes` | invariant | I4 | same |
| `ClosedHasNoLiveSeat` | invariant | I5 | same |
| `Conservation`, `SeatCountsConserved` | invariant, action | I6: the seven counts add up; seats change only by a plan; ended seats only grow | same |
| `OneAcceptedSpawnPerSeat`, `SpawnCountMatchesRuns` | invariant | the fold accepts one `spawn` per seat | same |
| `AtMostOneProcessPerSeat` | invariant | I9 | same |
| `ProcessBackedBySpawn` | invariant | a process runs only for a seat whose `spawn` the fold accepted, one start per accepted spawn | same |
| `Order` | invariant | rule 8: every seat in the `after` of a seat that has a run is Done | every safety configuration; not vacuous in `SwarmOrder` |
| `Apart` | invariant | rule 9: two live seats never collide | same |
| `Proof` | invariant | rule 10: a Done seat that has a check records a passing one | every safety configuration; not vacuous in `SwarmProof` |
| `BudgetGate` | action | rule 11: an accepted `spawn` is written only while the swarm is not broke | every safety configuration; not vacuous in `SwarmBudget` |
| `BudgetOnlyByUser` | action | rule 11: the budget changes only through an accepted `confirm` by the user | same |
| `StartedSeatsKeepTheirTerms` | action | a started seat keeps `need`, `after`, `owns` and `check` through every step | every safety configuration; not vacuous in `SwarmOrder`, `SwarmProof` |
| `UsageOnlyByItsOwner` | action | a seat's usage changes only by a line from that seat, and `lead` only by a `note` of the coordinator | every safety configuration; not vacuous in `SwarmBudget` |
| `OnlyGoodDecisions` | action | `decisions` change only by an accepted `decide` with a good key and a text that is not blank, and record its author | every safety configuration; not vacuous in `SwarmProof` |
| `EndedSeatProcessStops` | liveness | I10: a process whose seat is ended, or whose swarm is closed, is stopped | `SwarmLive` |
| `ClosedSwarmGoesQuiet` | liveness | after Closed, every process stops for good | `SwarmLive` |
| `CoordinatorCloseGoesQuiet` | liveness | if the coordinator closes, the swarm is Closed and every process stops | `SwarmLive` |
| `OpenSwarmEventuallyCloses`, `OpenSwarmGoesQuiet` | liveness | with `WF(CoordinatorClose)`, an open swarm closes and its processes stop | `SwarmLiveClose` |
| no deadlock | TLC deadlock check | I11 | `SwarmQuiet` |

The safety configurations are `Swarm`, `SwarmThreads`, `SwarmOrder`, `SwarmProof`, `SwarmBudget`, `SwarmQuiet`, `SwarmReduced`, `SwarmFull`. A property whose feature is off holds trivially there.

Fairness (`Spec`): weak fairness of `Reap(s)` for each seat, nothing else. Workers may run forever, the adversary may write forever, a dispatcher may stall. `FairCloseSpec` adds weak fairness of `CoordinatorClose`.

**Deadlock.** `Finished == Quiescent /\ UNCHANGED vars` is a disjunct of `Next`. The final state, `Quiescent`, is: swarm Closed, no process running, every dispatcher idle. TLC's deadlock check stays on (no `-deadlock` flag), so any other state without a successor is reported. With the adversary on, a line can always be appended, so the check bites only with it off: `SwarmQuiet` has only the honest writers, who write accepted lines only. `SwarmStrict` is the same model without `Finished`; TLC reports `Deadlock reached` at the closed quiet state, which shows the check is live.

## Results

`bash spec/check.sh` on this machine (32 cores, with other builds running at the same time, so the times are an upper bound):

| config | outcome | distinct states | time |
|---|---|---|---|
| `Swarm` | no error | 231,205 | 31 s |
| `SwarmThreads` | no error | 208,801 | 74 s |
| `SwarmOrder` | no error | 35,809 | 21 s |
| `SwarmProof` | no error | 116,813 | 16 s |
| `SwarmBudget` | no error | 131,185 | 13 s |
| `SwarmLive` | no error | 144,505 | 32 s |
| `SwarmLiveClose` | no error | 20,401 | 8 s |
| `SwarmQuiet` | no error, no deadlock | 113,893 | 15 s |
| `SwarmReduced` | no error | 10,979 | 6 s |
| `SwarmFull` | no error, same 10,979 | 10,979 | 12 s |
| `SwarmStrict` | deadlock, exit 11 (control) | 354 | 2 s |
| `SwarmReapCancelled` | liveness violated, exit 13 (control) | 26,285 | 4 s |
| `SwarmNaive` | `AtMostOneProcessPerSeat` violated, exit 12 | 14,045 | 2 s |
| `SwarmNaiveStale` | `ProcessBackedBySpawn` violated, exit 12 | 3,624 | 2 s |
| trace `honest` | ok, 23 steps | 24 | 3 s |
| trace `control` | no step fits at step 7 of 7, exit 1 (control) | 7 | 1 s |

Total 242 s.

`bash spec/mutants.sh` copies `Swarm.tla`, breaks one rule with `sed`, and checks that TLC reports the property that should catch it. All 20 mutants are caught in 38 s:

| mutant | what it breaks | caught by |
|---|---|---|
| `spawn-wrong-profile` | spawn with a profile other than the confirmed one | `Consent` |
| `spawn-twice` | spawn accepted twice | `OneAcceptedSpawnPerSeat` |
| `spawn-twice-two-processes` | same, seen as two processes | `AtMostOneProcessPerSeat` |
| `close-keeps-live-seats` | close that leaves live seats | `ClosedHasNoLiveSeat` |
| `close-settles-ended` | close that settles ended seats | `EndedStaysEnded` |
| `replan-drops-started` | replan that drops started seats | `StartedSeatsNeverLeave` |
| `confirm-after-start` | confirm of a started seat | `LifeOnlyMovesForward` |
| `note-revives-ended` | note that revives an ended seat | `LifeOnlyMovesForward` |
| `confirm-by-anyone` | confirm by anyone | `ConfirmsOnlyByUser` |
| `verify-ignored` | a dispatcher that ignores the verdict | `ProcessBackedBySpawn` |
| `reaper-idle` | an idle reaper | `EndedSeatProcessStops` |
| `reaper-unfair` | an unfair reaper | `EndedSeatProcessStops` |
| `spawn-ignores-after` | spawn without looking at `after` | `Order` |
| `spawn-ignores-budget` | spawn while the swarm is broke | `BudgetGate` |
| `done-ignores-check` | done accepted for a seat with a check and no passing one | `Proof` |
| `plan-accepts-collision` | a plan with two colliding seats that are not ordered | `Apart` |
| `replan-moves-started-after` | a replan that gives a started seat a new `after` | `Order` |
| `replan-moves-started-owns` | a replan that gives a started seat new `owns` | `StartedSeatsKeepTheirTerms` |
| `confirm-budget-by-anyone` | a budget-only `confirm` accepted from anyone | `BudgetOnlyByUser` |
| `decide-accepts-blank` | a decision with a blank text | `OnlyGoodDecisions` |

Each mutant runs with the features it needs switched on (`spawn-ignores-after` with `OrderingOn`, `plan-accepts-collision` with one path, and so on), set in `mutants.sh`.

## Trace validation

The proofs cover the fold. The dispatcher (claim, then verify) and the reaper live in the omp extension and are only modelled. `bash spec/trace.sh TAPE OPS` checks that a real run was a behaviour of the model. It follows Cirstea, Kuppe, Loillier and Merz, "Validating Traces of Distributed Programs Against TLA+ Specifications" (arXiv 2404.16075): the log constrains `Next`, and TLC must be able to consume the whole log.

**Inputs.**

- `TAPE`: a tape, `.jsonl`, in the format of `RULES.md`.
- `OPS`: the ops log the omp extension writes when `SWARM_OPS=FILE` is set, one JSON object per line:

| line | logged when |
|---|---|
| `{"t": ms, "pos": N, "op": "claim", "seat": "a", "profile": "p", "accepted": true}` | right after its `spawn` line was appended and read back; `accepted` is whether the fold took that line |
| `{"t": ms, "pos": N, "op": "start", "seat": "a"}` | the worker process starts |
| `{"t": ms, "pos": N, "op": "exit", "seat": "a", "how": "completed"}` (or `failed`, `aborted`) | the worker ends by itself; its `done`, `fail` or `cancel` line is appended right after |
| `{"t": ms, "pos": N, "op": "stop", "seat": "a"}` | the reaper stops a worker |

`pos` is the size of the tape file in bytes when the op happened. The op comes after every tape line that ends at or before byte `pos`, and before the rest.

**What it does.**

1. `spec/trace.py TAPE OPS WORKDIR` reads both files and merges them in that order. A tape line that does not parse, or parses but is not an event, is skipped with a note on stderr, as the reader skips it. A line the model cannot encode (a bad name, a bad path, a plan fault, a duplicate name) is written as the model's refused line, `badplan`, which the fold rejects too. An ops line outside the log format, a `pos` that goes back or lies past the end of the tape, or a `claim` with no `spawn` line before it, makes `trace.sh` print `FAIL` at once.
2. It fuses a `claim` op with the `spawn` line it belongs to, and an `exit` op with the `done` or `fail` line that follows it, so each pair is one step. The result is one list of steps.
3. It maps names to model values and writes `WORKDIR/TraceRun.tla` (the steps as `TraceLog`), `WORKDIR/TraceRun.cfg` (the constants and the properties to check), `WORKDIR/steps.txt` (the log lines behind each step) and copies `Swarm.tla` and `SwarmTrace.tla` next to them.
4. `trace.sh` runs TLC on that module and prints `ok` or `FAIL`. On `FAIL` it names the first step that does not fit, with the tape and ops lines behind it. Exit 0 or 1. Exit 2: wrong arguments, a missing file, no Java.

**How each step is checked** (`SwarmTrace.tla`, which extends `Swarm`):

| log entry | step of the model |
|---|---|
| a tape line | `Write(line)`, whoever wrote it. The fold may reject it; a rejected line changes nothing but the tape |
| a `spawn` line and its `claim` op | `ClaimLine(d, seat, profile)`: the dispatcher `d` appends the line and records the verdict. The logged `accepted` must equal the model's verdict |
| a `start` op | `Verify(d)` for a dispatcher that holds an accepted claim for the seat, and it must start a process |
| a rejected claim | nothing. `Verify` of a rejected claim starts nothing, so a `start` that relies on it finds no step |
| an `exit` op with a `done` or `fail` line by the seat after it | `FinishWith`: the line is written and the process ends |
| any other `exit` op (`aborted`, or no such line) | `WorkerCrashes`: the process ends and no line is written. A `cancel` line after it is an ordinary tape line |
| a `stop` op | `Reap(seat)`: a process runs for the seat, and the fold shows the seat ended or the swarm Closed |

TLC takes the steps in order. A step it cannot take leaves a state with no successor, which TLC reports as a deadlock; the `pc` of that state is the step. At every state TLC checks `Homes`, `TagShape`, `Conservation`, `ClosedHasNoLiveSeat`, `Consent`, `OneAcceptedSpawnPerSeat`, `SpawnCountMatchesRuns`, `AtMostOneProcessPerSeat`, `ProcessBackedBySpawn`, `Order`, `Apart` and `Proof`, and on every step the action properties of the safety configurations. A step that breaks one is reported with the same line. `TypeOK` is left out because it limits usage and budget to `Costs` and `Budgets`, which the generated configuration leaves empty, and the tape carries the real numbers. `Replay` is left out because it folds the whole tape at every step.

Dispatchers: the log does not name one, so each `claim` gets a dispatcher of its own, `d1`, `d2`, and so on. A `start` takes any dispatcher that holds an accepted claim for its seat. The trace does not require the swarm to be Open at the claim: a dispatcher with a stale view may append a `spawn` after a `close`, and the fold rejects it.

**Mapping the names.** Seats, profiles, threads and keys become strings, so TLC prints the real names. `user` and `coordinator` are the two actors, and a name that is not 1 to 32 characters of `A-Z a-z 0-9 _ -` cannot name a seat. A seat's `needs` becomes one element of `Needs` (`needs:bash,edit`), and `Covers` is computed from the offers, as `Profile::covers` does. A path becomes the elements described under "What is abstracted". `usage.micros` and `budget` are kept as numbers and must fit in TLC's 32-bit integers.

**What it cannot say.**

- A profile name must keep the same `tools` in every offer of the tape. The model has one `Covers`; the fold looks the profile up in the current offer. A tape that changes the tools of a name is reported as `FAIL`, with the name.
- A claim is paired with the earliest `spawn` line for the same seat and profile that no earlier claim took. Two dispatchers that race on one seat and profile and log their claims in the other order get a wrong pairing, and the verdict check fails. One more field would make the pairing exact: the size of the tape right after the `spawn` line was appended.
- Only dispatcher and reaper behaviour is validated. The tape lines are all accepted as writes, so the check does not say who may write a line; the fold's rules and the properties above do.
- It validates one run. It does not say the extension is right, only that this run could have come from the model.

**The pairs in `spec/traces/`.** Two are written by hand, in the real formats. One is a real run.

- `honest.tape.jsonl` and `honest.ops.jsonl`: a plan with `after`, `owns` and a `check`, an offer, a confirm with a budget, five claims (three accepted, two rejected: one that waits for the lexer, one over budget), starts, notes by seats and the coordinator, a decision, a post, a `done` with a passing check, a `fail`, a budget raised by the user, a `cancel` that the reaper acts on, and a `close`. 23 steps, `ok`.
- `textkit.tape.jsonl` and `textkit.ops.jsonl`: a real omp session on 2026-12-06. One Opus coordinator, five seats, each with its own files and its own check, the last one after the other four; five decisions, a budget of $2.00, 91 tape lines and 15 ops. The offer's list of profiles was cut down to the one that was cast, with its description replaced, and the byte positions in the ops log were moved to match; nothing else was changed. 96 steps, `ok`.
- `control.tape.jsonl` and `control.ops.jsonl`: two dispatchers claim one seat, the fold takes the first `spawn` and rejects the second, and both start a worker. The second `start` has no accepted claim behind it, so `trace.sh` prints `FAIL` at step 7 of 7 and exits 1. This is the log of the naive dispatcher of `SwarmNaive`.

`bash spec/check.sh` runs all three and expects `ok` for the first two and `FAIL` for the third.

**Adding a real pair.** Run a swarm with the ops log on, in a scratch state directory so the user's tapes stay as they are:

```
SWARM_HOME=$(mktemp -d) SWARM_OPS=/tmp/run.ops.jsonl omp
```

When the swarm has closed, the tape is `$SWARM_HOME/tapes/*.jsonl`. Read it for anything private first, then copy the pair into `spec/traces/` and check it:

```
cp $SWARM_HOME/tapes/*.jsonl spec/traces/live.tape.jsonl
cp /tmp/run.ops.jsonl spec/traces/live.ops.jsonl
bash spec/trace.sh spec/traces/live.tape.jsonl spec/traces/live.ops.jsonl
```

When it prints `ok`, add `trace live 0 "^ok" "trace validation, a live run"` to `spec/check.sh`. A `FAIL` is a finding: it names the step, and either the extension did something the model does not allow, or the log is missing something.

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

## Where `RULES.md`, the code and the model differ

`RULES.md` was brought in line with the code and the model this round. It now says that the reaper stops every ended seat, that consent holds for seats that have a run, that a replan treats the pick and the cast independently, and that a Cast seat may outlive the offer that named its profile. Nothing else differs except the abstractions listed above.

## Commands

```
bash spec/check.sh
bash spec/mutants.sh
bash spec/trace.sh TAPE OPS
```

One configuration, for example the main one:

```
java -XX:+UseParallelGC -cp ~/.local/share/tla2tools/tla2tools.jar tlc2.TLC -workers auto \
    -metadir /tmp/tlc-swarm/Swarm -config spec/Swarm.cfg spec/Swarm.tla
```

`SwarmNaive.cfg` and `SwarmNaiveStale.cfg` take `spec/SwarmNaive.tla` as the module. Exit codes: 0 no error, 11 deadlock, 12 invariant violated, 13 property violated (action or temporal). `-workers 1` gives the same counterexamples every time.

`trace.sh` leaves its files in `/tmp/tlc-swarm/trace/NAME/`, where `NAME` is the tape's file name without `.jsonl` (`honest.tape`); `TLC_WORK` moves the directory. They are `TraceRun.tla`, `TraceRun.cfg`, `steps.txt` and `tlc.out`. To run TLC by hand on one, `cd` there and run `java -cp ~/.local/share/tla2tools/tla2tools.jar tlc2.TLC -config TraceRun.cfg TraceRun.tla`.
