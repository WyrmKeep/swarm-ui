# Speed

Measured on an AMD Ryzen 9 5900XT, Linux 7.3, Rust 1.100.1, release build with fat LTO. Run it yourself:

```sh
cargo build --release && ./target/release/swarm bench
bun omp/bench.ts
```

"Typical" is the median, "worst" the 99th percentile of 200 to 400 runs. For rows marked batch it is the fastest and slowest of five batches of 200,000.

## Watching a worker costs one write

Each tool call a worker makes becomes one line on the tape. The first design for that is a hook script per call. This is what each way of writing that line costs.

| How the line gets written | Typical | Worst |
|---|---|---|
| A `node` process per line | 31.2 ms | 36.9 ms |
| A `python3` process per line | 10.9 ms | 13.1 ms |
| A `sh` process per line | 1.52 ms | 1.88 ms |
| `swarm note`, one native process per line | 0.73 ms | 0.97 ms |
| The omp extension: build the line and `writeSync` it on a descriptor it keeps open (batch) | 1.14 µs | 1.22 µs |
| The same write from Rust (batch) | 0.60 µs | 0.61 µs |

The extension is 27,000 times cheaper than a Node hook and 1,300 times cheaper than a shell hook. No process starts and no interpreter loads on that path.

Other harnesses use `swarm note`. An empty process (`/usr/bin/true`) costs 0.52 ms on this machine, so `swarm` adds about 0.2 ms to the floor.

## The fold

| | Typical | Worst |
|---|---|---|
| One line, parsed and applied (100,000 line tape, 11 MB) | 416 ns | 526 ns |
| One line, applied, already parsed | 25 ns | 28 ns |
| The whole 100,000 line tape | 41.6 ms | 52.6 ms |
| A line written by another thread reaches the fold (inotify wake, read, fold) | 19 µs | 36 µs |

## Seeking

The playhead can go to any line. The first version folded from the first line each time.

| | Typical | Worst |
|---|---|---|
| Before: fold from the first line | 1.16 ms | 2.58 ms |
| After: clone the nearest of 195 checkpoints and fold at most 511 lines | 7.2 µs | 16.8 µs |

## From input to the frame leaving the program

A real `tern-sdk` session writes to a terminal that discards the bytes. Each row covers the model update, the view build, the diff against the last frame and the encoding.

| | Before | After | Frame |
|---|---|---|---|
| A key press: move the selection in Members | 86 µs | 61 µs | 0.2 kB |
| A new line while live on Overview | 75 µs | 68 µs | 0.7 kB |
| A replay step on the Tape lens, 100,000 line tape | 222 µs | 84 µs | 1.1 kB |
| A replay step on the Board, 100,000 line tape | 1.29 ms (200 lines in view) | 0.52 ms (100 lines in view) | 1.3 kB |

The "before" column was measured while other jobs ran on the machine. The first two rows did not change in code, so their difference (8% and 15%) is the size of that noise.

What changed:

- The legend counted rejected lines by scanning the tape on every frame. The reel now keeps the count.
- The Tape lens scanned the tape once per seat for its lane and its last post. An index built as lines arrive answers both with binary searches.
- The Board keeps each post's node and each block of 25 posts, so a frame builds only the block the playhead is in. Its window went from 200 lines to 100.

- The page now sits in a split that fills the pane, so the Board's posts scroll under a header that stays put. That costs about 3 µs a frame: the first three rows were 78, 64 and 80 µs before it.
- Members is a list of Tern's own `agent` rows in place of a table beside a card. Moving the selection now changes one mark: 61 µs and 162 bytes, where the table took 82 µs and 1.1 kB.

Adding the 19 µs wake, a line written by a worker is in a frame on its way to Tern about 90 µs later.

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
| `swarm`, stripped | 1.5 MB |
| All 14 robot sprites | 50 kB |
| Sprites sent for one pose, once | 7 kB |
| The robot model | 7,288 triangles; all seven poses render in about 6 s |

## Where it falls short

- **The Board step is 0.52 ms, and its worst case is 0.70 ms.** The budget was 1 ms. 0.36 ms of it is `tern-sdk` reconciling about 100 message nodes that did not change. A smaller window would cut it further; a fix inside the SDK would cut it properly.
- **Cold start is 0.2 ms above an empty process.** A static binary would remove the dynamic loader. Static glibc did not link on this machine, and musl's allocator would slow the fold, so it stays dynamic.
- **Parsing is 94% of the fold.** `serde_json` allocates a `String` per field. Borrowing from the line would roughly halve it. At 416 ns a line it is inside the 1 µs budget, so it was left.
- **Tern's reduce-motion signal never arrives.** The panel honours it, and Tern 0.9 does not send it. `swarm ui --still` turns motion off by hand until it does.
- **Frame cost in Tern was measured headless.** A real window on a real GPU was not profiled.
