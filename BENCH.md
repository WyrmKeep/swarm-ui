# Speed

Measured on an AMD Ryzen 9 5900XT, Linux 7.3, Rust 1.100.1, release build with fat LTO. Run it yourself:

```sh
cargo build --release && ./target/release/swarm bench
bun omp/bench.ts
```

"Typical" is the median, "worst" the 99th percentile of 200 to 400 runs. For rows marked batch it is the fastest and slowest of five batches of 200,000. The numbers on this page were taken again after ordering, ownership, checks, cost and decisions went into the fold; "What the new rules cost" below compares them with the ones before.

## Watching a worker costs one write

Each tool call a worker makes becomes one line on the tape. The first design for that is a hook script per call. This is what each way of writing that line costs.

| How the line gets written | Typical | Worst |
|---|---|---|
| A `node` process per line | 35.0 ms | 41.1 ms |
| A `python3` process per line | 11.9 ms | 13.6 ms |
| A `sh` process per line | 1.60 ms | 2.05 ms |
| `swarm note`, one native process per line | 0.77 ms | 1.28 ms |
| The omp extension: build the line, with the seat's usage, and `writeSync` it on a descriptor it keeps open (batch) | 1.46 µs | 1.68 µs |
| The same write from Rust (batch) | 0.62 µs | 0.65 µs |

The extension is 24,000 times cheaper than a Node hook and 1,100 times cheaper than a shell hook. No process starts and no interpreter loads on that path.

`swarm note` from a shell costs a process. An empty process (`/usr/bin/true`) costs 0.52 ms on this machine, so `swarm` adds about 0.25 ms to the floor.

## The fold

| | Typical | Worst |
|---|---|---|
| One line, parsed and applied (100,000 line tape, 11 MB) | 450 ns | 595 ns |
| One line, applied, already parsed | 45 ns | 53 ns |
| The whole 100,000 line tape | 45.0 ms | 59.5 ms |
| A line written by another thread reaches the fold (inotify wake, read, fold) | 18 µs | 42 µs |

## Seeking

The playhead can go to any line. The first version folded from the first line each time.

| | Typical | Worst |
|---|---|---|
| Before: fold from the first line | 2.34 ms | 4.62 ms |
| After: clone the nearest of 195 checkpoints and fold at most 511 lines | 12.6 µs | 33.4 µs |

## From input to the frame leaving the program

A real `tern-sdk` session writes to a terminal that discards the bytes. Each row covers the model update, the view build, the diff against the last frame and the encoding.

| | First version | Now | Frame |
|---|---|---|---|
| A key press: move the selection in Members | 86 µs | 70 µs | 0.2 kB |
| A key press: move the selection in Graph | | 113 µs | 1.2 kB |
| A new line while live on Overview | 75 µs | 84 µs | 0.8 kB |
| A replay step on the Tape lens, 100,000 line tape | 222 µs | 93 µs | 1.1 kB |
| A replay step on the Board, 100,000 line tape | 1.29 ms (200 lines in view) | 0.54 ms (100 lines in view) | 1.4 kB |

The machine was not idle for either column (other jobs ran, load average near 5 for "now"), so read a difference under 15% as noise.

What changed:

- The legend counted rejected lines by scanning the tape on every frame. The reel now keeps the count.
- The Tape lens scanned the tape once per seat for its lane and its last post. An index built as lines arrive answers both with binary searches.
- The Board keeps each post's node and each block of 25 posts, so a frame builds only the block the playhead is in. Its window went from 200 lines to 100.

- The page now sits in a split that fills the pane, so the Board's posts scroll under a header that stays put. That costs about 3 µs a frame.
- Members is a list of Tern's own `agent` rows in place of a table beside a card. Moving the selection changes one mark: 162 bytes, where the table took 1.1 kB.
- Graph sends its drawing as one SVG image. Moving the selection sends it again: 1.2 kB.

Adding the 18 µs wake, a line written by a worker is in a frame on its way to Tern about 100 µs later.

## What the new rules cost

The fold now also orders seats, keeps their paths apart, wants a passing check, adds up usage and holds a budget. Same machine, same bench, before and after:

| | Before | After |
|---|---|---|
| One line, parsed and applied | 416 ns | 450 ns |
| One line, applied, already parsed | 25 ns | 45 ns |
| The whole 100,000 line tape | 41.6 ms | 45.0 ms |
| Seek through a checkpoint | 7.2 µs | 12.6 µs |
| Seek from the first line | 1.16 ms | 2.34 ms |
| The extension writes one note | 1.14 µs | 1.46 µs |
| `swarm`, stripped | 1.5 MB | 2.0 MB |

- Applying a line costs 20 ns more. A plan is now judged for cycles and collisions, a spawn adds up what was spent, and a seat carries three more fields. The first version of the plan rule cloned every seat and cost 70 ns; judging a borrowed view brought it to 45 ns.
- A seek costs more because a checkpoint is a bigger state to clone and each line it replays costs more.
- A note is longer: it carries the seat's running usage.

What a checked result and the jail cost at run time:

| | Typical |
|---|---|
| `swarm done` for a seat with a check, above the check itself | one process, about 0.8 ms |
| The dispatcher's wait for a check still running when the next seat is claimed | the check's own time, 10 s at most |
| A seat's shell call inside the jail (`SWARM_JAIL=1`), above plain `bash` | 13 ms (15 ms against 2.2 ms, 60 runs each, at a load average near 20; `omp/JAIL.md` has a quieter measurement) |

What the checks themselves take on this machine:

| | Time |
|---|---|
| `./check.sh`, everything | 2 min 47 s |
| of which TLC, 15 configurations and 3 traces | 2 min 9 s; `spec/TLA.md` has each |
| TLC fitting the real 91-line run to the model | 96 steps |
| `cargo mutants -p swarm-tape` | 421 mutants on 8 jobs; not timed |
| Each fuzz target | 5 min by choice: 145 thousand, 8.6 million and 329 thousand runs |

## From `/swarm` to the panel

Measured in a real Tern window, from the moment the Enter key was sent to an omp session (the `tern send` that presses it takes 9 ms of each figure):

| | Before | After |
|---|---|---|
| The panel shows the task | when the coordinator's plan lands: about 3 minutes in the first real run | 24 ms |
| `/swarm ui` to a running panel process | not measured | 55 ms |
| An open panel moves to a new tape | up to 1 s (it polled) | 10 ms, of which 9 ms is the query that looks (inotify on the pointer directory) |

`/swarm` writes the task to a new tape itself, before the model has read a word. The coordinator's first plan fills that tape.

## In Tern

From Tern's own frame counters (`tern ctl perf`), headless at 2x scale:

| | Frames | CPU per frame |
|---|---|---|
| Three seconds at rest | 0 | none |
| One replay step, robot hop and light pulse included | 130 over 1.5 s | median 0.09 ms, worst 4.6 ms |

No frame was deferred. The robot draws nothing while still: it moves once when a line arrives and once when the phase changes.

## Weight

| | Size |
|---|---|
| `swarm`, stripped | 2.0 MB |
| All 14 robot sprites | 50 kB |
| Sprites sent for one pose, once | 7 kB |
| The robot model | 7,288 triangles; all seven poses render in about 6 s |

## Where it falls short

- **The Board step is 0.54 ms, and its worst case is 1.0 ms.** The budget was 1 ms. 0.36 ms of it is `tern-sdk` reconciling about 100 message nodes that did not change. A smaller window would cut it further; a fix inside the SDK would cut it properly.
- **Cold start is 0.25 ms above an empty process.** A static binary would remove the dynamic loader. Static glibc did not link on this machine, and musl's allocator would slow the fold, so it stays dynamic.
- **Parsing is 90% of the fold.** `serde_json` allocates a `String` per field. Borrowing from the line would roughly halve it. At 450 ns a line it is inside the 1 µs budget, so it was left.
- **The first version of the new TLA+ model took three times as long to check**, 5 min 18 s here and 33 minutes on a four-core CI runner. Two things cost the time: the adversary tried all 648 possible lines in every state, and the fit checks ran even where ordering and paths were switched off. The adversary now tries only lines that can be accepted and that change something, an invariant (`CandidatesComplete`) checks that this set leaves no accepted line out, and the total is 2 min 9 s. What is still true: with every new rule switched on at once, two seats did not finish in ten minutes. Each rule is checked with two seats in a configuration of its own, and all of them together with one seat.
- **A seat that reports no usage counts as free.** The budget stops spawns on what the tape was told. A harness that reports nothing spends without limit.
- **Tern's reduce-motion signal never arrives.** The panel honours it, and Tern 0.9 does not send it. `swarm ui --still` turns motion off by hand until it does.
- **Frame cost in Tern was measured headless.** A real window on a real GPU was not profiled.
