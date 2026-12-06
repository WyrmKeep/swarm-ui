# The tape and its fold

The reference is `crates/tape/src/fold.rs`. This page states the same rules in words, for the TLA+ spec, the Lean proofs and anyone writing to a tape from another language.

## A line

```json
{"t": 1765000000000, "by": "coordinator", "e": {"post": {"to": "parser", "body": "You own src/parser.rs."}}}
```

- `t`: the writer's clock in milliseconds. Used for display and stall detection, never for order.
- `by`: `user`, `coordinator`, or a seat's name.
- `e`: one event, an object with exactly one key.
- In `cast` and `picks`, a seat named twice takes its last entry.
- A line's position in the file is its order. Writers append with one `write` on a descriptor opened with `O_APPEND`. Lines start with `{"t":`; a reader that meets a line it cannot parse tries again from each later `{"t":` inside it and keeps the first that parses, so a torn fragment costs only itself. A writer whose `write` returns short reports an error; it does not write the rest.

## Events

| Event | Fields | Optional fields |
|---|---|---|
| `plan` | `goal {title, line}`, `threads [{id, title, goal}]`, `seats [{name, thread, task}]` | per seat: `needs [tool]`, `after [seat]`, `owns [path]`, `check "command"` |
| `offer` | `profiles [{name, model, tools, about}]`, `picks {seat: {profile, why}}` | per profile: `typical {micros, seats}` |
| `confirm` | `cast {seat: profile}` or `budget`, or both | |
| `spawn` | `seat`, `profile` | `model` |
| `note` | `text` | `tool`, `usage` |
| `post` | `to`, `body` | |
| `decide` | `key`, `text` | |
| `done` | | `summary`, `check {exit, ms}`, `usage` |
| `fail` | | `error`, `usage` |
| `cancel` | `seat` | `reason` |
| `close` | | `outcome` |

- `usage` is `{input, output, cache_read, cache_write, micros}`: tokens, and the cost in millionths of a US dollar. A missing number is 0. It is the seat's total so far, not an increment: each report replaces the one before.
- `budget` is in millionths of a US dollar. `0` lifts the limit.
- A path in `owns` is relative to the project. It may not start with `/`. Split on `/`, with empty parts dropped, it has at least one part and no part is `.` or `..`. A path covers itself and everything below it. Two paths overlap when the parts of one are a prefix of the parts of the other, so `src` and `src/lexer.rs` overlap and `src` and `srcs` do not.
- `typical` is the median cost of one seat on that profile in this machine's past tapes, and how many seats it was taken over. It is there to be shown.
- In `note`, the fold reads `usage` and, from a seat, `text`. It does not read `tool`.

## State

```
Swarm = Empty
      | Open   { goal, threads, seats: [Seat], profiles, decisions, budget, lead, posts, opened, heard, led }
      | Closed { goal, threads, seats: [Settled], decisions, budget, lead, posts, opened, closed, outcome }

Seat    = { name, thread, task, needs, after, owns, check, pick?, said, usage, life }
Settled = { name, thread, task, after, owns, check, said, usage, at, how: Ended }

Life  = Planned
      | Cast     { profile }
      | Spawning { run }
      | Active   { run, seen, doing }
      | Ended    { at, how: Ended }

Ended = Done      { run, summary, check? }
      | Failed    { run, error }
      | Cancelled { run?, reason }

Run      = { profile, model, at }
Decision = { key, by, text, at }
```

- `started` means Spawning, Active or Ended. `live` means Spawning or Active.
- `lead` is the coordinator's `usage`.
- `spent` is `lead.micros` plus the `usage.micros` of every seat.
- The swarm is `broke` when `budget > 0` and `spent >= budget`.
- Two seats `collide` when a path one owns overlaps a path the other owns.

## Rules

`apply(swarm, line)` either accepts the line and returns the next state, or rejects it and leaves the state untouched. A reader applies every line in order and ignores rejections, so the fold is total.

| State | Event | By | Accepted when | Effect |
|---|---|---|---|---|
| Empty | `plan` | coordinator | the plan is well formed, and its seats fit together | Open, every seat Planned, `budget` 0 |
| Empty | anything else | | never | |
| Closed | anything | | never | |
| Open | `plan` | coordinator | well formed; every started seat still has a thread in the new plan (its own entry's thread if the plan lists it, else the thread it had); and the seats that result fit together | goal and threads replaced. A listed seat that exists keeps its life and takes the new thread and task. A seat not yet started also takes the new `needs`, `after`, `owns` and `check`; then, each on its own: its pick is dropped if the picked profile no longer covers the needs, and a Cast seat returns to Planned if its cast profile no longer covers them (a profile that is no longer on offer covers nothing). A new seat is Planned. An unlisted seat is dropped unless it has started |
| Open | `offer` | coordinator | profile names are unique; every pick names an existing seat and a profile in this offer that has every tool the seat needs | profiles replaced; each picked seat stores its pick. A seat already Cast stays Cast, even on a profile the new offer left out, and can still be spawned on it; the next plan returns it to Planned |
| Open | `confirm` | user | the cast is not empty or a budget is given; every entry of the cast names an existing seat that has not started and a known profile that covers the seat's needs | each named seat becomes Cast with that profile; a given `budget` replaces the budget |
| Open | `spawn` | coordinator | the seat is Cast with exactly this profile; every seat in its `after` is Done; the swarm is not broke | Spawning |
| Open | `note` | the seat | the seat is live | Active, `doing` = the text; a given `usage` replaces the seat's |
| Open | `note` | coordinator | always | a given `usage` replaces `lead` |
| Open | `post` | anyone | a seat recipient exists; a seat sender is live | `posts` + 1; a seat sender becomes Active and its `said` + 1 |
| Open | `decide` | anyone | the key is 1 to 32 characters of `A-Z a-z 0-9 _ -`; the text is not blank; a seat sender is live | the decision replaces the one with the same key, in its place, or is added last; a seat sender becomes Active |
| Open | `done` | the seat | the seat is live; if the seat has a `check`, the line carries `check` with `exit` 0 | Ended Done, with the `check` the line carried; a given `usage` replaces the seat's |
| Open | `fail` | the seat | the seat is live | Ended Failed; a given `usage` replaces the seat's |
| Open | `cancel` | user, coordinator | the seat exists and has not ended | Ended Cancelled, keeping its run if it had one |
| Open | `close` | user, coordinator | always | Closed; every seat that has not ended becomes Cancelled with reason `closed` |

A plan is well formed when its goal has a title, thread ids are unique, seat names are unique, names and ids are 1 to 32 characters of `A-Z a-z 0-9 _ -`, no seat is named `user` or `coordinator`, every seat's thread is in the plan, and every path a seat owns has the form above.

Seats fit together when all three hold. They are checked on the seats that would result, in this order:

1. Every name in a seat's `after` is the name of a seat.
2. No seat waits for itself, directly or through other seats.
3. For every two seats that have not ended and that collide, one names the other in its `after`.

A started seat keeps the `needs`, `after`, `owns` and `check` it started with, whatever a later plan says.

A profile covers a seat when it has every tool in the seat's `needs`. A profile with no `tools` list has every tool.

## What follows from the rules

1. **Total and deterministic.** `apply` is a function. A rejected line changes nothing.
2. **One direction.** A seat's life only moves Planned → Cast → Spawning → Active → Ended, skipping forward at most as the table allows. Ended never changes. A replan may move Cast back to Planned, and never moves a started seat.
3. **Consent.** A seat that has a run carries the profile the latest accepted `confirm` naming it gave. (A seat cancelled before it ran has no run and needs no confirm.)
4. **Homes.** In every Open or Closed state each seat's thread is one of the threads.
5. **No orphans on paper.** A Closed swarm holds only ended seats, because its seat type has no other variant.
6. **Conservation.** planned + cast + spawning + active + done + failed + cancelled = seats.
7. **Replay.** The state after `n` lines depends on those `n` lines only.
8. **Order.** Every seat named in the `after` of a seat that has a run is Done.
9. **Apart.** Two live seats never collide.
10. **Proof.** A Done seat that has a `check` carries a `check` with `exit` 0.
11. **Budget.** A `spawn` is accepted only while the swarm is not broke. Only a `confirm` by the user changes the budget.

Rule 9 follows from rules 2 and 8 and from "fit together": two seats that collide and have not ended are ordered by `after`, and the later one does not start until the earlier one is Done.

## Outside the fold

The fold says what is true on paper. Two processes act on it:

- **A dispatcher** starts a seat's process only after it appended `spawn` and saw the fold accept that very line (claim, then verify). If the line was rejected it starts nothing.
- **A reaper** stops the process of every seat the fold shows ended, however it ended, and of every seat when the swarm is Closed. Stopping only the cancelled ones is not enough: `spec/SwarmReapCancelled.cfg` shows a worker whose seat was ended by a `fail` line and that runs for ever.

With both, at most one process ever runs per seat, and every process whose seat ended is eventually stopped.

Three more things happen outside the fold, and the fold trusts their result as it trusts `by`:

- **The check is run by the writer of `done`.** `swarm done` runs the seat's `check` and writes `done` with its result only when it exits 0. The fold cannot tell a real run from a forged `check` field.
- **Ownership of files is enforced by the harness.** The fold keeps two colliding seats from running at once. Keeping a seat's edits inside its `owns` is the work of the omp extension.
- **Usage is reported by the harness.** A seat that reports no usage counts as free.

## Digest

`Swarm::digest` (`crates/tape/src/digest.rs`) prints a state without its clock fields, so two implementations of the fold can be compared line by line:

```
empty
open posts=3 budget=500 lead=40 decided=span,errors threads=x,y profiles=p,q [a@x#1?p{edit}<>|src/a.rs|!$12:active(p);b@y#0?-{}<a>||$0:planned]
closed posts=3 budget=500 lead=40 decided=span,errors threads=x,y [a@x#1$12:done(p)+;b@y#0$0:cancelled(-)]
```

- `budget` and `lead` are in millionths of a dollar. `decided` lists the decision keys in order.
- An open seat is `name@thread#said?pick{needs}<after>|owns|!$micros:life`. `pick` is `-` for no pick. `!` is there only when the seat has a `check`. `micros` is the seat's `usage.micros`.
- A settled seat is `name@thread#said$micros:how`.
- `life` is `planned`, `cast(p)`, `spawning(p)`, `active(p)`, `done(p)`, `failed(p)` or `cancelled(p)`, with `cancelled(-)` for a seat that never ran. `done(p)+` is a Done seat that carries a `check` with `exit` 0.

A trace file (`proofs/traces/*.trace`) alternates a tape line with a verdict line: `+ <digest>` when the line was accepted, `- <digest>` when it was rejected, the digest being the state after the line.
