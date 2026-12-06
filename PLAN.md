# swarm-ui: the plan

A swarm panel for omp, drawn natively by Tern. Inspired by Antigravity's Swarm UI; built on a different idea.

This is the design the build followed. [README.md](README.md) shows the result and [BENCH.md](BENCH.md) has the measurements, shortfalls included.

## 1. The idea

**A swarm is a tape.** Every fact about a swarm (the plan, who was offered which model, what the user confirmed, each spawn, each line a worker said, each result) is one line appended to one file. Nothing else is stored.

Everything on screen is a pure function of a prefix of that tape:

```
view = render(fold(tape[0..playhead]), lens)
```

"Live" means the playhead rides the end of the tape, exactly as a terminal pane rides the end of its scrollback. Scrub back and every lens (Overview, Board, Members, Tape) shows the swarm as it was at that line. Press play and the swarm happens again, one post at a time.

That is the twist. Antigravity replays inside its Graph tab; here the transport sits in the dock and belongs to the whole page. It is the mental model a terminal user already has, so it needs no explaining.

## 2. What cannot be removed

1. Several processes on several models write facts at once. None may wait for another.
2. The page must be consistent at every moment, including past ones.
3. Any participant may die at any time (worker, coordinator, the UI) without stalling or corrupting the rest.
4. No worker starts on a model the user has not confirmed.
5. A key press shows its result in under 100 ms. A tool call in a worker pays close to nothing for being observed.

## 3. What the tape makes disappear

| Antigravity has | Here |
|---|---|
| `plan.json`, rewritten by the coordinator | a `plan` line on the tape |
| A narrator agent keeping `view.json` current | the fold |
| A monitor agent on a timer watching for stalls | `stalled` is derived from the tape and the clock |
| A board server with channels and a cache | the tape is the board |
| A roster store and status sync | the fold |
| A replay built into one tab | the playhead, for every lens |
| An RPC channel from the UI back to the agent | the UI appends `confirm` and `cancel` lines like anyone else |
| Locks | none: `O_APPEND` gives a total order, and the order arbitrates every race |

Races are settled by one rule: **claim by appending, then read back to learn whether you won.** A dispatcher that wants to start a worker appends `spawn` and starts the process only if the fold accepted that line at its position. Two dispatchers, or a spawn racing a re-cast, cannot both win.

## 4. The data model

One JSON object per line: `{"t": <ms>, "by": "<actor>", "e": {<event>}}`. `by` is `user`, `coordinator` or a seat's name. The line's position in the file is its sequence number; `t` is for display and stall detection only.

Eleven events:

| Event | By | Meaning |
|---|---|---|
| `plan` | coordinator | Goal (title, line), threads (groups by outcome), seats (one named piece of work each, in one thread, with the tools it needs). A seat may also say which seats it comes `after`, which paths it `owns`, and a `check` command that proves its work. Replaces the previous plan. |
| `offer` | coordinator | The agent profiles found on this machine, and for each seat the one the coordinator recommends, with the sentence of the profile that justifies it. Each profile carries what a seat on it has typically cost here. |
| `confirm` | user | The cast: seat → profile. And, or instead, a budget. Only the user's line counts. |
| `spawn` | coordinator | A claim to start a seat on its confirmed profile, with the resolved model. Rejected while a seat it comes after is not Done, and once the budget is spent. |
| `note` | a seat, the coordinator | What it is doing now, with which tool, and what it has used so far. Also its heartbeat. |
| `post` | anyone | A message on the board: from, to, body. |
| `decide` | anyone | A choice every seat follows, under a key. The latest per key stands. |
| `done` / `fail` | a seat | Its result or its error, with its usage. Terminal. A seat with a check is Done only by a line that carries a passing run of it. |
| `cancel` | user, coordinator | Stops a seat. Terminal. |
| `close` | user, coordinator | Ends the swarm. Every seat still live is cancelled by the fold itself. |

A seat's life is a sum type; each variant holds only what exists in that state:

```mermaid
stateDiagram-v2
    [*] --> Planned: plan
    Planned --> Cast: confirm
    Cast --> Cast: confirm (re-cast)
    Cast --> Spawning: spawn (profile matches the cast)
    Spawning --> Active: first note or post by the seat
    Spawning --> Done: done
    Active --> Done: done
    Spawning --> Failed: fail
    Active --> Failed: fail
    Planned --> Cancelled: cancel, close
    Cast --> Cancelled: cancel, close
    Spawning --> Cancelled: cancel, close
    Active --> Cancelled: cancel, close
    Done --> [*]
    Failed --> [*]
    Cancelled --> [*]
```

The swarm itself is `Empty | Open | Closed`. `Closed` holds only settled seats, so a closed swarm with a running worker cannot be written down.

What is deliberately not stored:

- **Phase** (empty, planning, pre-flight, spawning, active, stalled, error, complete) is a function of the seats and the clock.
- **Stalled** is `live and silent for longer than the limit`. It needs no event, so it cannot disagree with the tape.
- **Counts, thread progress, who waits on whom, what was spent and whether the budget is reached** are folds.

The fold is total: a line that is malformed, out of order, from the wrong actor or against the life cycle is rejected and counted, and changes nothing. Readers therefore agree on the state whatever was appended, in whatever interleaving.

## 5. Invariants

| # | Invariant | Held by |
|---|---|---|
| I1 | The fold is a total, deterministic function of the tape prefix | types, property tests, Lean |
| I2 | A seat's state only moves along the diagram; terminal states absorb | types, Lean, TLA+ |
| I3 | A seat is live only if a `confirm` by the user named its profile, and it runs on that profile | fold, Lean, TLA+, the omp spawn gate |
| I4 | Every seat sits in exactly one thread that exists | fold, Lean |
| I5 | A closed swarm has no live seat | types (`Closed` cannot hold one), Lean, TLA+ |
| I6 | `done + failed + cancelled + live + waiting = seats` at every prefix | Lean, property tests |
| I7 | The fold of a prefix equals the incremental fold stopped at that line (replay is exact) | property tests, the breaker test |
| I8 | Appends by concurrent writers never interleave within a line; a torn line is skipped, never mis-read | the breaker test |
| I9 | At most one process is ever started for a seat (claim-then-verify) | TLA+ |
| I10 | A worker whose seat was cancelled or closed is eventually stopped (no orphans) | TLA+ liveness, the omp reaper |
| I11 | The system never deadlocks: there are no locks, and every wait is on the tape with a timeout | TLA+ |
| I12 | A reader that dies and restarts reaches the same state as one that never died | the breaker test |
| I13 | A seat that has a run had only Done seats in its `after` | fold, Lean, TLA+ |
| I14 | Two live seats never own overlapping paths | fold (the plan orders them), Lean, TLA+; the omp edit guard keeps each seat inside its own |
| I15 | A Done seat that has a check carries a passing run of it | fold, Lean, TLA+ |
| I16 | No seat starts once the swarm has spent its budget, and only the user changes the budget | fold, Lean, TLA+ |

## 6. The parts

```mermaid
flowchart LR
    subgraph omp["omp (one process)"]
        coord["coordinator + swarm skill"]
        ext["extension: appends lines in-process, gates spawns, reaps cancelled workers"]
        workers["workers (task subagents)"]
    end
    other["other harnesses"] -- "swarm post / note" --> tape
    coord -- "swarm plan / offer / wait" --> tape
    ext -- "append (one write, no spawn)" --> tape[("tape.jsonl")]
    workers -. "lifecycle + intents" .-> ext
    tape --> ui["swarm ui: Tern-native app"]
    ui -- "confirm / cancel / close" --> tape
    tape -. "tail" .-> ext
```

- **`swarm`**, one Rust binary. It is the CLI, the fold, and the UI. No daemon, no server, no interpreter. It also runs a seat's check (`swarm check`, `swarm done`), prints the standing part of a seat's brief (`swarm brief`), a handover page (`swarm resume`), a report (`swarm report`) and an OpenTelemetry trace (`swarm export --otel`).
- **The omp extension**, TypeScript running inside omp. It listens to omp's own subagent events and appends lines with one `write` on a file descriptor it keeps open. It asks the binary only at decision points: the spawn gate, a seat's brief, and a finished seat's check. It sums each worker's and the coordinator's usage, refuses an edit outside a seat's paths, and can put each seat's shell in a jail (`omp/JAIL.md`).
- **The skill**, plain Markdown: how a coordinator decides whether a task is a swarm, plans it, and runs it through the CLI.
- **The UI**, a Tern screen surface over the Tern Surface Protocol (`tern-sdk`). Tern lays out, draws and animates; the program sends what is on screen. Outside Tern, `swarm status` prints the same state as text.

Not a web page. Tern already draws tables, tabs, sliders and agent rows natively and themes them; a browser pane would be heavier and would look foreign.

## 7. The page

```
head     [robot]  Goal title   line · 48 posts over 3h 25m            [Live]  [Close…]
tabs     Overview   Board 48   Members 23   Graph   Tape
view     the lens, a table at full width beside the selected item's card
dock     ⏮ ◀ ▶ ▶|   ────────●──────  4 of 48 · 20:53 (+1s)   1×      keys
```

| Lens | Shows |
|---|---|
| Overview | Stats (seats done, running, spent against the budget, posts), then threads as a table with their cost beside the selected thread's seats, and the decisions |
| Board | Every post and decision, numbered, beside the selected one in full. In replay the selection follows the playhead |
| Members | The coordinator, then who is working, waiting and finished, one native `agent` row each: thread, task, model, tool calls, tokens, cost, time; what a waiting seat waits for; a passed check; and under a working seat the tool it runs now and why. Enter opens a member's facts, last post and brief |
| Graph | One node per seat, an arrow to each seat that waits for it, drawn as themed SVG, beside the selected seat |
| Tape | A lane per seat with its activity along the tape, beside the post under the playhead |

Every state is designed, and the robot has a pose for it:

| State | When | The page | Robot |
|---|---|---|---|
| Empty | no tape | what a swarm is and the one command that starts it | asleep, muted |
| Planning | plan with no seats, or no offer yet | the goal, a skeleton where threads will be | thinking, accent |
| Pre-flight | a seat without a confirmed profile | the cast: each seat, its recommended profile and why; one primary, Confirm | thinking, pending |
| Spawning | cast complete, nothing active yet | seats appear optimistically at the moment of the claim | waving, accent |
| Active | a seat is working | the lenses above | working, accent |
| Stalled | every live actor silent past the limit | which seat went quiet and for how long | shrugging, warning |
| Error | a seat failed and nothing is live | what failed, in its own words; the coordinator decides what to retry | alarmed, error |
| Complete | closed, unless every seat that ran failed | the result and the totals | cheering, success |

Craft rules, all from Tern's design guide: sans surface, one page not a pile of cards, kinds before CSS, tones and span tokens instead of colours, sizes in line and character units, one primary action, keys shown where their action is. Node ids are seat names and post numbers, so a live update patches in place and nothing remounts.

Perceived latency:

- `/swarm` opens the tape with the task as its goal before the coordinator has read a word, so the panel shows the ask and the planning state at once. The coordinator's first plan fills that same tape.
- A confirm or cancel shows at once, before its line is read back from the tape; the fold then agrees or corrects it.
- A cast that waits for the user shows in replay too, with one key back to live, and the pane's status follows the live swarm, never the playhead.
- The result is animated, never the wait: a state change eases in under 250 ms, exits ease out, and a new state interrupts the old one.
- Keyboard first: Tab switches lenses, j/k moves, Space plays, ←/→ steps, Home/End jumps, L returns to live.
- `reduce_motion` from the terminal turns every loop off.

## 8. The robot

Built in Blender from a script, so it can be rebuilt. One low-poly model, seven poses, rendered as stills with transparency. Two passes per pose: the body in neutral materials, and its lights (eyes, antenna, chest) as a mask.

At run time Tern paints the mask in the current tone's own colour, straight from the theme, and moves the figure with CSS transforms on the compositor. So the robot matches the user's theme exactly, light or dark, and changes state by swapping two small images. It moves once when a line arrives and once when the phase changes, and draws no frames otherwise.

## 9. Pre-flight

Before anything spawns, the coordinator appends an `offer`: the profiles discovered on the machine (name, model, tools, description) and one recommendation per seat with the profile's own words as the reason. A seat that needs a tool the profile lacks cannot be cast to it. `swarm offer` adds to each profile what a seat on it has typically cost in this machine's past tapes. The UI shows the cast and that cost; the user changes what they like, sets a budget if they want one, and confirms. In omp the extension refuses any spawn that the tape has not accepted, and refuses a model's attempt to confirm on the user's behalf or to type into the panel while a decision waits there.

## 10. Speed

| Hop | Budget |
|---|---|
| A worker's tool call, observed | one `write` of one line, in-process |
| `swarm` cold start for a CLI call | under 2 ms |
| A new line to the fold | under 1 µs per line |
| Seek to any line of a 100 000 line tape | under 1 ms (checkpoints) |
| A key press to the frame leaving the program | under 1 ms |
| A new line to the frame leaving the program | under 5 ms (inotify, no polling) |
| Robot | no frames while still; compositor transforms only |

Each is measured against the obvious first version (a shell, Python or Node hook per call; a fold from zero per seek; a full rebuild per frame), and the numbers go in `BENCH.md`, shortfalls included.

## 11. Proof and tests

- **TLA+** (`spec/`): the tape, the fold's guards, the coordinator, the user, a dispatcher and workers that can crash, and writers that append anything at all. TLC checks I2, I3, I5, I9, I13 to I16 as safety, I10 and termination as liveness, and the absence of deadlock.
- **Trace validation** (`spec/trace.sh`): the tape of a real run and the log of what the extension's dispatcher and reaper did are checked, step by step, to be a behaviour of that model.
- **Lean 4** (`proofs/`): the fold as a function, with I1 to I6 and I13 to I16 proved for every tape, not just the ones a model checker reaches.
- **Differential**: Lean emits traces and the states it derives; the Rust fold must derive the same.
- **The test meant to break it**: 64 writers append at full speed, some dying mid-line, some lying about who they are, some sending events out of order, while a reader is killed and restarted at random. At the end every reader, the incremental fold and the fold from zero must agree line for line, and no seat may be live in a closed swarm.
- **Fuzzing and mutation** (`fuzz/`): three fuzz targets on the reader and the fold, and `cargo mutants` on the tape crate to show the tests notice a changed rule.
- **Evals** (`eval/`): twelve tasks with hidden acceptance tests, each given to one agent and to a swarm. This measures what the proofs cannot: whether the swarm did the job better.

## 12. Repository

```
crates/tape     events, fold, invariants (no I/O)
crates/swarm    CLI, tail, UI
omp/            extension, jail, broker
skills/swarm/   the coordinator's skill
tern/           palette command for Tern
robot/          Blender script, poses, renders
spec/  proofs/  TLA+ and Lean
fuzz/           fuzz targets
eval/           tasks, runner, failure labels
```

No comments in code, anywhere. `./check.sh` runs a comment scan, format, lints, tests, the Lean build and TLC; a pull request merges only when it is green at its head.
