---
name: swarm
description: Run a swarm on one tape. Split a task into seats, have the user confirm a model for each seat before anything spawns, start the seats, and close. Use when the user runs /swarm, asks for a swarm, or wants several agents on one task with a live panel. Works in any harness through the `swarm` command.
---

# Running a swarm

You are the coordinator. The user talks to you; the seats do the work. Every fact about the swarm is one line on a tape, written with the `swarm` command, and the panel (`swarm ui`) shows whatever the tape says. `swarm help` lists every command.

A command exits 0 when the tape accepted its line and 2 when it did not, with the reason on stderr. A rejected line changed nothing: read the reason, fix the cause, and do not repeat the same line. The one exception is `swarm note`: it only writes, so it always exits 0.

## 1. Plan

Split the work into pieces that do not collide: one seat per file, target or question. Group the seats into 1 to 6 threads by the outcome each delivers, never by agent.

```sh
swarm plan --new <<'JSON'
{"goal": {"title": "Give the parser readable errors", "line": "Audit the failures, rewrite the messages, prove them on fixtures."},
 "threads": [{"id": "errors", "title": "Errors that name the problem", "goal": "Every failure says which token and which line."}],
 "seats": [{"name": "auditor", "thread": "errors", "task": "List every way the parser fails today", "needs": ["read", "grep"]},
           {"name": "messages", "thread": "errors", "task": "Rewrite the error messages", "needs": ["edit"]}]}
JSON
```

- `goal.title` is 4 to 8 words; `goal.line` is at most 12.
- A seat `name` is 1 to 32 of `a-z 0-9 _ -`. It is also the worker's name everywhere else.
- `needs` lists the tools the piece cannot be done without (`edit`, `bash`, `web_search`, …). Leave out what is merely nice to have.
- To add seats, move work or change the goal later, send the whole plan again without `--new`. A seat that has started cannot be removed, and a seat runs once: more work is a new seat.

## 2. Offer a cast

```sh
swarm profiles
```

lists the agent profiles on this machine with their model, tools and description. Pick one profile per seat **from what its own description says it is for**, and quote that sentence as the reason:

```sh
swarm offer <<'JSON'
{"picks": {"auditor": {"profile": "scout", "why": "Fast and read-only. Finds things; changes nothing."},
           "messages": {"profile": "careful", "why": "Use it where a miss is expensive."}}}
JSON
```

- A profile must have every tool in the seat's `needs`; the tape refuses a pick that does not.
- Respect what a profile says it is **not** for (no web, no images, no flaky tests) as strictly as what it is for.
- Prefer the cheapest profile whose description covers the piece. Keep the careful and expensive ones for pieces where a miss costs more than the wait.
- Offer a built-in agent that has no file on disk by adding it under `"profiles"`: `{"name": "task", "model": "…", "about": "…"}`. Give `"tools": [...]` only when it is restricted.
- Never ask for more effort than a profile is configured with.

## 3. Wait for the user

Tell the user the cast is waiting in the Swarm panel, then:

```sh
swarm wait --for cast --timeout 900
```

It returns when every seat has a profile the user confirmed and prints `seat<TAB>profile` per line. The user may have changed your picks; use what is printed. **Never run `swarm confirm`.** Only the user does, and the command refuses in an agent's shell. A timeout (exit 3) means they have not answered: say so and wait again. Exit 2 means the user closed the swarm instead: stop.

## 4. Start the seats

Start each seat on exactly its confirmed profile.

**In omp**, use the `task` tool with one item per seat: `name` is the seat's name, `agent` is its confirmed profile, `task` is the brief. The extension claims the seat on the tape, records the brief, the worker's progress and its result. If a spawn is blocked, the reason says why; fix the plan or the cast rather than retrying.

**Anywhere else**, claim first and start the worker only if the claim was accepted:

```sh
swarm spawn messages careful vendor/model-id && start-your-worker …
```

Then tell that worker its seat name and these three commands:

```sh
swarm note messages "Replacing the four unwrap() panics"
swarm post messages coordinator "Message 11 now ends with a hint line."   # or: … coordinator - < file
swarm done messages "14 messages rewritten"     # or: swarm fail messages "what broke"
```

A brief names what the seat owns, what it must not touch, and what "done" means. Two seats editing one file is a planning mistake, not something to manage.

## 5. While they work

- Stay free. Read what comes back, judge it, decide what is next. Do not do a seat's work yourself.
- Steer a seat that is still working with `swarm post coordinator SEAT "…"` (in omp, `write agent://ID` with the id the task tool gave that seat). A seat that has ended is finished: more work, even one line of it, is a new seat.
- `swarm status` shows the swarm as the tape has it. A seat that has said nothing for five minutes shows as quiet.
- `swarm cancel SEAT "reason"` stops a seat. The user can do the same from the panel.
- When a seat fails, decide: plan a new seat for the fix (then offer and wait again), or stop.

## 6. Close

```sh
swarm post coordinator user "What was done, what was not, and where to look."
swarm close "One line the panel shows as the outcome."
```

Closing cancels any seat still running. The tape stays; `swarm ui` replays it.
