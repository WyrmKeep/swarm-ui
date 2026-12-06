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
- A `note` may name the tool the seat is running: `{"note": {"text": "Running the tests", "tool": "bash"}}`. It is there to be shown; the fold reads only `text`.
- A line's position in the file is its order. Writers append with one `write` on a descriptor opened with `O_APPEND`. Lines start with `{"t":`; a reader that meets a line it cannot parse tries again from each later `{"t":` inside it and keeps the first that parses, so a torn fragment costs only itself. A writer whose `write` returns short reports an error; it does not write the rest.

## State

```
Swarm = Empty
      | Open   { goal, threads, seats: [Seat], profiles, posts, opened, heard, led }
      | Closed { goal, threads, seats: [Settled], posts, opened, closed, outcome }

Seat    = { name, thread, task, needs, pick?, said, life }
Settled = { name, thread, task, said, at, how: Ended }

Life  = Planned
      | Cast     { profile }
      | Spawning { run }
      | Active   { run, seen, doing }
      | Ended    { at, how: Ended }

Ended = Done      { run, summary }
      | Failed    { run, error }
      | Cancelled { run?, reason }

Run   = { profile, model, at }
```

`started` means Spawning, Active or Ended. `live` means Spawning or Active.

## Rules

`apply(swarm, line)` either accepts the line and returns the next state, or rejects it and leaves the state untouched. A reader applies every line in order and ignores rejections, so the fold is total.

| State | Event | By | Accepted when | Effect |
|---|---|---|---|---|
| Empty | `plan` | coordinator | the plan is well formed | Open, every seat Planned |
| Empty | anything else | | never | |
| Closed | anything | | never | |
| Open | `plan` | coordinator | well formed, and every started seat still has a thread in the new plan (its own entry's thread if the plan lists it, else the thread it had) | goal and threads replaced. A listed seat that exists keeps its life and takes the new thread and task. A seat not yet started also takes the new needs; then, each on its own: its pick is dropped if the picked profile no longer covers the needs, and a Cast seat returns to Planned if its cast profile no longer covers them (a profile that is no longer on offer covers nothing). A new seat is Planned. An unlisted seat is dropped unless it has started |
| Open | `offer` | coordinator | profile names are unique; every pick names an existing seat and a profile in this offer that has every tool the seat needs | profiles replaced; each picked seat stores its pick. A seat already Cast stays Cast, even on a profile the new offer left out, and can still be spawned on it; the next plan returns it to Planned |
| Open | `confirm` | user | the cast is not empty; every entry names an existing seat that has not started and a known profile that covers the seat's needs | each named seat becomes Cast with that profile |
| Open | `spawn` | coordinator | the seat is Cast with exactly this profile | Spawning |
| Open | `note` | the seat | the seat is live | Active, `doing` = the text |
| Open | `post` | anyone | a seat recipient exists; a seat sender is live | `posts` + 1; a seat sender becomes Active and its `said` + 1 |
| Open | `done` | the seat | the seat is live | Ended Done |
| Open | `fail` | the seat | the seat is live | Ended Failed |
| Open | `cancel` | user, coordinator | the seat exists and has not ended | Ended Cancelled, keeping its run if it had one |
| Open | `close` | user, coordinator | always | Closed; every seat that has not ended becomes Cancelled with reason `closed` |

A plan is well formed when its goal has a title, thread ids are unique, seat names are unique, names and ids are 1 to 32 characters of `A-Z a-z 0-9 _ -`, no seat is named `user` or `coordinator`, and every seat's thread is in the plan.

A profile covers a seat when it has every tool in the seat's `needs`. A profile with no `tools` list has every tool.

## What follows from the rules

1. **Total and deterministic.** `apply` is a function. A rejected line changes nothing.
2. **One direction.** A seat's life only moves Planned → Cast → Spawning → Active → Ended, skipping forward at most as the table allows. Ended never changes. A replan may move Cast back to Planned, and never moves a started seat.
3. **Consent.** A seat that has a run carries the profile the latest accepted `confirm` naming it gave. (A seat cancelled before it ran has no run and needs no confirm.)
4. **Homes.** In every Open or Closed state each seat's thread is one of the threads.
5. **No orphans on paper.** A Closed swarm holds only ended seats, because its seat type has no other variant.
6. **Conservation.** planned + cast + spawning + active + done + failed + cancelled = seats.
7. **Replay.** The state after `n` lines depends on those `n` lines only.

## Outside the fold

The fold says what is true on paper. Two processes act on it:

- **A dispatcher** starts a seat's process only after it appended `spawn` and saw the fold accept that very line (claim, then verify). If the line was rejected it starts nothing.
- **A reaper** stops the process of every seat the fold shows ended, however it ended, and of every seat when the swarm is Closed. Stopping only the cancelled ones is not enough: `spec/SwarmReapCancelled.cfg` shows a worker whose seat was ended by a `fail` line and that runs for ever.

With both, at most one process ever runs per seat, and every process whose seat ended is eventually stopped.

## Digest

`Swarm::digest` (`crates/tape/src/digest.rs`) prints a state without its clock fields, so two implementations of the fold can be compared line by line:

```
empty
open posts=3 threads=x,y profiles=p,q [a@x#1?p{edit}:active(p);b@y#0?-{}:planned]
closed posts=3 threads=x,y [a@x#1:done(p);b@y#0:cancelled(-)]
```

An open seat is `name@thread#said?pick{needs}:life`, with `-` for no pick. A settled seat is `name@thread#said:how`. `life` is `planned`, `cast(p)`, `spawning(p)`, `active(p)`, `done(p)`, `failed(p)` or `cancelled(p)`, with `cancelled(-)` for a seat that never ran.

A trace file (`proofs/traces/*.trace`) alternates a tape line with a verdict line: `+ <digest>` when the line was accepted, `- <digest>` when it was rejected, the digest being the state after the line.
