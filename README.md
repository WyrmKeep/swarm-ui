# swarm-ui

A swarm panel for the omp coding agent, drawn natively by [Tern](https://docs.stencil.so/tern/). Put several agents on one task, see who is doing what, and rewind the whole thing when you want to know how it went.

![A swarm replayed in the panel: pre-flight, seats starting, posts on the board, a seat failing, a fix, and the close](docs/replay.gif)

## The idea

A swarm is a tape. The plan, the models you approved, every spawn, every message and every result is one line appended to one file. The panel stores nothing else. Each tab shows the tape folded up to a playhead.

Live means the playhead sits at the end of the tape, the way a terminal sits at the end of its scrollback. Drag it back and Overview, Board, Members and Tape all show the swarm as it was at that line. Press space and it happens again.

## Try it

```sh
git clone https://github.com/WyrmKeep/swarm-ui && cd swarm-ui
cargo install --path crates/swarm
swarm ui --demo
```

That plays a recorded swarm of six seats in a Tern pane. In any other terminal `swarm ui` prints the same state as text.

## Use it with omp

```sh
omp plugin link .
```

Then, in omp:

```
/swarm give the parser readable error messages
```

1. The panel opens with your task on it while the coordinator plans. It splits the work into seats and offers a model for each one, quoting the line of the agent profile that made it choose.
2. Nothing starts yet. The panel shows the cast. Change what you like with `m`, then press Enter.
3. Each seat starts on the model you confirmed. If the coordinator tries another one, omp refuses the spawn.
4. Briefs, progress and results land on the board as they happen. `x` cancels a seat, `Shift+C` closes the swarm.
5. A seat runs once. If the coordinator wants more from a finished seat it plans a new one, and you confirm that too.

![Pre-flight: five seats, a recommended profile for each, and one button](docs/preflight.png)

![Members: two seats working with the tool each one runs, one waiting, two finished](docs/members.png)

Members shows one row per seat: its thread, its task, its model, its tool calls and its time. A working seat also shows the tool it runs now and why. Enter opens a member: its facts, its last post and its brief.

The plugin brings the `/swarm` command, the `swarm` skill the coordinator follows, and an extension that turns omp's own subagent events into tape lines. It adds about a microsecond to each tool call a worker makes.

Tern users can also link `tern/` (`tern plugin link tern`) for two palette commands: open the panel, play the demo.

## Keys

| Key | Does |
|---|---|
| `Tab`, `Shift+Tab` | Next and previous tab |
| `j`, `k` | Move the selection |
| `Space` | Play or pause the tape |
| `←`, `→` | Step one line back or forward |
| `Home`, `End` | The start of the tape, and live |
| `s` | Playback speed |
| `Enter` | Confirm the cast in pre-flight; in Members, open or close the selected member; on the Board, move the playhead to the selected post |
| `x` | In Members, cancel the selected seat |
| `q` | Quit |

## The robot

![Seven poses on a light and a dark background](docs/robot.png)

It is one Blender model, built by `robot/build.py` and rendered in seven poses, one per state of the swarm. Each pose is two small images: the body, and a mask of its lights. Tern paints the mask in the colour your theme uses for that state, so the eyes are your theme's blue, amber, red or green. It hops once when a line arrives and is still otherwise.

## Other agents

Anything that can run a command can join a swarm:

```sh
swarm plan --new < plan.json        # goal, threads, seats
swarm offer < offer.json            # a model per seat, with the reason
swarm wait --for cast               # until the user confirms
swarm spawn lexer builder           # exit 0 means the tape accepted the claim
swarm note lexer "Adding Span to Token"
swarm done lexer "41 tests pass"
swarm close "Readable errors, 14 fixtures"
```

`skills/swarm/SKILL.md` is the coordinator's guide, written for any harness. `spec/RULES.md` is the file format and every rule the fold applies.

## Why trust it

- **The rules are proved.** `proofs/` models the fold in Lean 4 and proves, for every possible tape, that a finished seat never changes, that no seat runs on a model the user did not confirm, and that a closed swarm holds no running seat. The Rust fold replays 16,000 lines generated from that model and must agree on each one.
- **The races are checked.** `spec/` is a TLA+ model of the tape with writers that append anything at any time. TLC finds no way to start two workers for one seat. The same model with a dispatcher that checks first and acts later breaks within eight states, which is why a spawn is a claim written to the tape and read back.
- **One test tries to break it.** 64 writers at full speed, torn lines, forged authors, readers killed and restarted. Every reader must end on the same state, line for line.
- **It is fast, and the numbers are in [BENCH.md](BENCH.md)**, shortfalls included. A key press reaches a frame in 61 µs. The panel draws no frames at rest.
- **It ran for real.** One Opus coordinator directed 18 DeepSeek seats through the panel to build a small flashcards site: 26 minutes, 84 passing tests, two casts confirmed with Enter. Every claim, brief, progress note and result is on the tape. That run found eight things to fix; a second run checked the fixes.

One limit to know: the tape trusts whoever writes `by: user`. `swarm confirm` refuses to run in an agent's shell, and in omp the extension also stops the model from confirming the cast, steering a finished seat or touching the tape file. That stops an honest model. It is not a sandbox.

[PLAN.md](PLAN.md) has the design. [CONTRIBUTING.md](CONTRIBUTING.md) says how a change lands.

## Credits

The panel is inspired by the Swarm view in Google's Antigravity. Tern draws it, through [`tern-sdk`](https://github.com/stencil-hq/tern-sdk). MIT licensed.
