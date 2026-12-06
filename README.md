# swarm-ui

A swarm panel for the omp coding agent, drawn natively by [Tern](https://docs.stencil.so/tern/). Put several agents on one task, see who is doing what and what it costs, and rewind the whole thing when you want to know how it went.

![A swarm replayed in the panel: pre-flight, seats starting, posts on the board, a seat failing, a fix, and the close](docs/replay.gif)

## The idea

A swarm is a tape. The plan, the models you approved, every spawn, every message, every decision and every result is one line appended to one file. The panel stores nothing else. Each tab shows the tape folded up to a playhead.

Live means the playhead sits at the end of the tape, the way a terminal sits at the end of its scrollback. Drag it back and Overview, Board, Members, Graph and Tape all show the swarm as it was at that line. Press space and it happens again.

## Try it

```sh
git clone https://github.com/WyrmKeep/swarm-ui && cd swarm-ui
cargo install --path crates/swarm
swarm ui --demo
```

That plays a recorded swarm of seven seats in a Tern pane. In any other terminal `swarm ui` prints the same state as text.

## Use it with omp

```sh
omp plugin link .
```

Then, in omp:

```
/swarm give the parser readable errors
```

1. The panel opens with your task on it while the coordinator plans. It first decides whether the task is worth a swarm at all; a change in one file is not, and it says so and does the work itself.
2. It writes down what the pieces share (a type, a file format, a signature), splits the work into seats, and offers a model for each one, quoting the line of the agent profile that made it choose.
3. Nothing starts yet. The panel shows the cast, and what a seat on each profile has cost on this machine before. Change a profile with `m`, set a budget with `b`, then press Enter.
4. Each seat starts on the model you confirmed, when its turn comes. omp refuses a spawn on another model, a spawn of a seat that still waits for another, and any spawn once the budget is spent.
5. A seat owns its files. omp refuses its edits anywhere else, and refuses other seats' edits there. A seat with a check is done only when the check passes; if it cannot pass, the seat has failed and its error holds the check's output.
6. Briefs, progress, decisions and results land on the board as they happen. `x` cancels a seat, `b` changes the budget, `Shift+C` closes the swarm.
7. A seat runs once. If the coordinator wants more from a finished seat it plans a new one, and you confirm that too.

![Pre-flight: six seats, a recommended profile and its typical cost for each, a budget, and one button](docs/preflight.png)

![Members: a seat held by a failed one, finished seats with their checks, cost and time](docs/members.png)

Members shows one row per seat: its thread, its task, its model, its tool calls, its tokens, its cost and its time. A working seat also shows the tool it runs now and why; so does the coordinator. A waiting seat shows which seats it waits for. Enter opens a member: what it owns, what it is after, its check, its last post and its brief.

![Graph: seats as nodes, an arrow from each seat to the seats that wait for it, the selected seat beside it](docs/graph.png)

Graph draws the plan: one node per seat, an arrow from a seat to each seat that waits for it, seats that can run together side by side.

The plugin brings the `/swarm` command, the `swarm` skill the coordinator follows, and an extension that turns omp's own subagent events into tape lines. It adds about a microsecond to each tool call a worker makes.

Tern users can also link `tern/` (`tern plugin link tern`) for two palette commands: open the panel, play the demo.

## What a plan can say

The coordinator writes these; the tape enforces them. `spec/RULES.md` has the exact rules.

| In the plan | Means | Enforced by |
|---|---|---|
| `"after": ["lexer"]` | This seat starts only when `lexer` is Done | The tape rejects the spawn until then |
| `"owns": ["src/parser/"]` | This seat edits these paths and no others | The tape rejects a plan where two seats share a path and neither waits for the other; omp refuses the edits |
| `"check": "cargo test -p parser"` | The seat is Done only when this command exits 0 | `swarm done` runs it; the tape rejects a `done` without a passing run |
| `swarm decide KEY "TEXT"` | A choice every seat must follow | Every seat started afterwards gets it in its brief |
| A budget, set by you | No seat starts once the swarm has spent it | The tape rejects the spawn; only you can raise it |

Each seat's brief ends with a part omp adds itself: what the seat owns, what others own, its check, the results of the seats it waited for, and every decision so far.

## Keys

| Key | Does |
|---|---|
| `Tab`, `Shift+Tab` | Next and previous tab |
| `j`, `k` | Move the selection |
| `Space` | Play or pause the tape |
| `←`, `→` | Step one line back or forward |
| `Home`, `End` | The start of the tape, and live |
| `s` | Playback speed |
| `m` | In pre-flight, the next profile for the selected seat |
| `b` | Set, raise or lift the budget. Nothing changes until Enter |
| `Enter` | Confirm the cast in pre-flight; in Members, open or close the selected member; in Graph, open the selected seat in Members; on the Board, move the playhead to the selected post |
| `x` | In Members and Graph, cancel the selected seat |
| `q` | Quit |

## After a run

```sh
swarm report                # one Markdown page: outcome, totals, threads, seats, failures, decisions, a timeline
swarm export --otel         # the tape as an OpenTelemetry trace, ready to POST to a collector's /v1/traces
swarm resume                # where an open swarm stands and what waits on whom
```

`/swarm resume` in omp hands an open swarm to a new session: it cancels the seats whose workers died with the old one and gives the coordinator the page `swarm resume` prints. After a compaction the coordinator gets that page too.

The export follows the OpenTelemetry GenAI conventions for agent spans (v0.1.0, still marked Development): the swarm, a span per seat that ran, a span per tool call, with tokens and the model on each. It was read back from a Jaeger collector.

## The robot

![Seven poses on a light and a dark background](docs/robot.png)

It is one Blender model, built by `robot/build.py` and rendered in seven poses, one per state of the swarm. Each pose is two small images: the body, and a mask of its lights. Tern paints the mask in the colour your theme uses for that state, so the eyes are your theme's blue, amber, red or green. It hops once when a line arrives and is still otherwise.

## The command line

The panel, the extension and the coordinator all go through one binary. `swarm help` lists every command; these are the ones a coordinator uses:

```sh
swarm plan --new < plan.json        # goal, threads, seats with after, owns and check
swarm decide coordinator token-span "A Token carries span: {start, end}."
swarm offer < offer.json            # a model per seat, with the reason
swarm wait --for cast               # until the user confirms
swarm spawn lexer builder           # exit 0 means the tape accepted the claim
swarm wait --for ready parser       # until the seats parser waits for are Done
swarm status                        # who waits for whom, what was spent, which checks passed
swarm close "Readable errors, 14 fixtures"
```

`skills/swarm/SKILL.md` is the coordinator's guide. `spec/RULES.md` is the file format and every rule the fold applies.

## Why trust it

- **The rules are proved.** `proofs/` models the fold in Lean 4 and proves, for every possible tape: a finished seat never changes; no seat runs on a model the user did not confirm; a closed swarm holds no running seat; a seat that ran had only Done seats before it; two running seats never own overlapping paths; a Done seat with a check carries a passing one; and no seat starts once the budget is spent. The Rust fold replays 16,000 lines generated from that model and must agree on each one.
- **The races are checked.** `spec/` is a TLA+ model of the tape with writers that append anything at any time. TLC finds no way to start two workers for one seat. The same model with a dispatcher that checks first and acts later breaks within eight states, which is why a spawn is a claim written to the tape and read back.
- **Real runs are checked against that model.** With `SWARM_OPS` set, the extension logs what its dispatcher and reaper did. `spec/trace.sh` has TLC confirm that the tape and that log together are a behaviour the model allows. Two real runs fit, in 96 and 147 steps; the first is in `spec/traces/` and runs with every check.
- **One test tries to break it.** 64 writers at full speed, torn lines, forged authors, readers killed and restarted. Every reader must end on the same state, line for line.
- **The tests are tested.** `cargo mutants` changes the fold 421 ways; 388 are caught, 30 do not compile, 2 hang, and the one that survives changes nothing a caller can see. Three fuzz targets ran 9 million inputs against the reader and the fold without a failure. [fuzz/README.md](fuzz/README.md) has the commands.
- **It is fast, and the numbers are in [BENCH.md](BENCH.md)**, shortfalls included. A key press reaches a frame in under 0.2 ms. The panel draws no frames at rest.
- **It ran for real.** One Opus coordinator directed 18 DeepSeek seats through the panel to build a small flashcards site: 26 minutes, 84 passing tests. With this version it built a five-module text library: five seats, each with its own files and its own check, the last one waiting for the other four; 2 minutes 50 seconds, 56 passing tests, 46 cents. And a small expression language, where it wrote the shared types and twelve decisions first: five seats, 22 minutes, $1.56, and all 45 hidden acceptance tests passed. The tapes replay.

Whether a swarm beats one agent on a given task is a separate question, and so far the answer here is no. `eval/` holds twelve small tasks with hidden acceptance tests and a runner that gives each one to a single agent and to a swarm, then records who passed, how long it took and what it cost. In the three pairs run so far both sides passed, and the swarm cost two to thirteen times as much and was never faster; on the expression language one Opus agent alone took 3 minutes 18 seconds and 74 cents. Three pairs of small tasks are an anecdote. [eval/README.md](eval/README.md) has the runs, how to make more, and what a result does and does not show.

Two limits to know:

- **The tape trusts whoever writes `by: user`.** `swarm confirm` refuses to run in an agent's shell, and in omp the extension stops the model from confirming the cast, typing into the panel while a decision waits for you, steering a finished seat or touching the tape file. That stops an honest model. It is not a sandbox. Starting omp with `SWARM_JAIL=1` puts each seat's shell under bubblewrap, where the tape and other seats' files are read-only and Tern cannot be reached; [omp/JAIL.md](omp/JAIL.md) says what that stops and what it does not. The coordinator's shell is never jailed.
- **A check is as good as the command.** The tape proves the command exited 0 for whoever wrote the `done` line. It cannot prove the command tests the right thing.

[PLAN.md](PLAN.md) has the design. [CONTRIBUTING.md](CONTRIBUTING.md) says how a change lands.

## Credits

The panel is inspired by the Swarm view in Google's Antigravity. Tern draws it, through [`tern-sdk`](https://github.com/stencil-hq/tern-sdk). MIT licensed.
