---
name: swarm
description: Run a swarm on one tape in omp. Decide whether the task should be a swarm at all, split it into seats that own their files and prove their result with a check, have the user confirm a model and a budget before anything spawns, start the seats in order, and close. Use when the user runs /swarm, asks for a swarm, or wants several agents on one task with a live panel.
---

# Running a swarm

You are the coordinator. The user talks to you; the seats do the work. Every fact about the swarm is one line on a tape, written with the `swarm` command, and the panel (`swarm ui`) shows whatever the tape says. `swarm help` lists every command.

A command exits 0 when the tape accepted its line and 2 when it did not, with the reason on stderr. A rejected line changed nothing: read the reason, fix the cause, and do not repeat the same line. `swarm note` only writes, so it always exits 0.

## 0. Decide whether this is a swarm

A swarm costs several times what one agent costs. It pays only when the work really is parallel. Go ahead when all three hold:

- There are at least three pieces that touch different files.
- Each piece can be proved on its own: a test, a build, a command that exits 0.
- Whatever the pieces share (a type, a file format, a function signature) can be written down before they start.

Otherwise do the task yourself. Tell the user in one sentence why, and end the tape: `swarm close "Not a swarm: the change is in one module."`

How many seats:

| The work | Seats |
|---|---|
| One file, one idea, or steps that each need the one before | None. Do it yourself |
| 3 to 5 independent pieces | One seat per piece |
| 6 to 12 independent pieces | One seat per piece, and one last seat that checks the whole |
| More than 12 | Waves, ordered with `after`. Never more seats than independent pieces |

## 1. Fix what the seats share, then plan

Before you split the work, settle each choice that more than one piece depends on: a type, a file format, a function signature, a naming rule. You record them right after the plan, below, so every seat gets them in its brief.

Then split the work into pieces that do not collide, and group the seats into 1 to 6 threads by the outcome each delivers, never by agent.

```sh
swarm plan --new <<'JSON'
{"goal": {"title": "Give the parser readable errors", "line": "Audit the failures, rewrite the messages, prove them on fixtures."},
 "threads": [{"id": "errors", "title": "Errors that name the problem", "goal": "Every failure says which token and which line."}],
 "seats": [
  {"name": "auditor", "thread": "errors", "task": "List every way the parser fails today",
   "needs": ["read", "grep"], "owns": ["notes/failures.md"]},
  {"name": "messages", "thread": "errors", "task": "Rewrite the error messages",
   "needs": ["edit", "bash"], "after": ["auditor"], "owns": ["src/parser/errors.rs"],
   "check": "cargo test -p parser errors"},
  {"name": "verifier", "thread": "errors", "task": "Run every fixture and report what still reads badly",
   "needs": ["bash"], "after": ["messages"], "check": "cargo test -p parser"}]}
JSON
```

- `goal.title` is 4 to 8 words; `goal.line` is at most 12.
- A seat `name` is 1 to 32 of `a-z 0-9 _ -`. It is also the worker's name everywhere else.
- `needs` lists the tools the piece cannot be done without (`edit`, `bash`, `web_search`, …). Leave out what is merely nice to have.
- `owns` lists the files and folders the seat may edit, relative to the project (`src/parser/` covers everything below it). omp refuses its edits anywhere else, and refuses other seats' edits there. Give every seat that edits an `owns`. A seat that only reads needs none.
- `after` names the seats that must be Done before this one starts. Use it when a seat needs another's result, and always when two seats own the same path: the tape rejects a plan where two seats share a path and neither waits for the other.
- `check` is one shell command, run in the project folder, that exits 0 only when the seat's work is right. Make it as narrow as the seat's piece and fast. The seat is Done only when it passes; a seat that cannot pass it fails.
- To add seats, move work or change the goal later, send the whole plan again without `--new`. A seat that has started keeps what it started with and cannot be removed, and a seat runs once: more work is a new seat.

Now record what you settled, one line per choice. A seat that must choose something others depend on records it the same way, under its own name:

```sh
swarm decide coordinator token-span "A Token carries span: {start, end}, byte offsets, end exclusive."
```

## 2. Offer a cast

```sh
swarm profiles
```

lists the agent profiles on this machine with their model, tools and description. Pick one profile per seat **from what its own description says it is for**, and quote that sentence as the reason:

```sh
swarm offer <<'JSON'
{"picks": {"auditor": {"profile": "scout", "why": "Fast and read-only. Finds things; changes nothing."},
           "messages": {"profile": "careful", "why": "Use it where a miss is expensive."},
           "verifier": {"profile": "careful", "why": "Use it where a miss is expensive."}}}
JSON
```

- A profile must have every tool in the seat's `needs`; the tape refuses a pick that does not.
- Respect what a profile says it is **not** for (no web, no images, no flaky tests) as strictly as what it is for.
- Prefer the cheapest profile whose description covers the piece. Keep the careful and expensive ones for pieces where a miss costs more than the wait. The panel shows the user what a seat on each profile has cost on this machine before.
- Offer a built-in agent that has no file on disk by adding it under `"profiles"`: `{"name": "task", "model": "…", "about": "…"}`. Give `"tools": [...]` only when it is restricted.
- Never ask for more effort than a profile is configured with.

## 3. Wait for the user

Tell the user the cast is waiting in the Swarm panel, then:

```sh
swarm wait --for cast --timeout 900
```

It returns when every seat has a profile the user confirmed and prints `seat<TAB>profile` per line. The user may have changed your picks, and may have set a budget; use what is printed. **Never run `swarm confirm`, and never type into the panel.** Only the user does. A timeout (exit 3) means they have not answered: say so and wait again. Exit 2 means the user closed the swarm instead: stop.

## 4. Start the seats

Start each seat on exactly its confirmed profile, with the `task` tool: one item per seat, `name` is the seat's name, `agent` is its confirmed profile, `task` is the brief. Start together every seat that waits for nobody. Start each of the others when the seats it is `after` are Done: `swarm wait --for ready SEAT` returns at that moment. A finished worker's check may still be running when its result reaches you, so wait for the tape, not for the worker.

Write each brief as if the seat knows nothing: what to deliver and in which file, what form the result takes, and what done means. omp adds the standing part itself: what the seat owns, what others own, its check, the results of the seats it is after, and every decision so far.

If a spawn is blocked, the reason says why. Do not retry the same call:

- **It waits for a seat that has not finished.** Run `swarm wait --for ready SEAT`, then start it. Exit 2 means a seat it waits for failed or was cancelled: plan a new seat for that work and put the waiting seat `after` the new one.
- **The budget is spent.** Tell the user what was spent and what is left to do. They raise the budget in the panel; `swarm wait --for budget` returns when they have.
- **Not cast, or another profile.** Use the profile `swarm status` shows.

## 5. While they work

- Stay free. Read what comes back, judge it, decide what is next. Do not do a seat's work yourself.
- Steer a seat that is still working with `write agent://ID`, using the id the task tool gave that seat. A seat that has ended is finished: more work, even one line of it, is a new seat.
- `swarm status` shows the swarm as the tape has it: who waits for whom, what was spent, and which checks passed. A seat that has said nothing for five minutes shows as quiet.
- `swarm decisions` lists what has been decided. When a result changes something other seats rely on, record it with `swarm decide` before you start the seats that depend on it.
- `swarm cancel SEAT "reason"` stops a seat. The user can do the same from the panel.
- A seat whose check did not pass has failed, and its error holds the check's output. Decide: plan a new seat for the fix (then offer and wait again), or stop.
- If your context was compacted, or you take over a swarm you did not start, `swarm resume` prints where it stands and what waits on you.

## 6. Check the whole, then close

Checks prove pieces. Before you close, prove that the pieces work together: run the project's own tests or build yourself, or let the last seat do it. If that fails, plan a seat for the fix.

```sh
swarm post coordinator user "What was done, what was not, what it cost, and where to look."
swarm close "One line the panel shows as the outcome."
```

Closing cancels any seat still running. The tape stays: `swarm ui` replays it and `swarm report` prints it as one page.
