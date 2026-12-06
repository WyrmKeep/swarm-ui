# Swarm eval

Does a swarm beat one good agent on a coding task? At what cost? How does it fail when it fails?

This directory holds twelve small coding tasks, a runner that gives each task to omp once alone (`single`) and once as a swarm (`swarm`), a hidden test suite that decides pass or fail, a failure labeller and a report. Python 3 standard library only. Node 20 or later is needed for the Node tasks.

## What is measured

For every task and mode, one record: did the hidden tests pass, wall seconds, cost and tokens as omp reported them. In swarm mode also what the tape says it spent, how many times the runner had to confirm the cast (interventions), and how many seats were planned, done and failed.

The pass test is binary. It says nothing about how clean the code is.

## Why these kinds

A swarm costs a planning step, a confirmation and a coordinator that keeps talking. It should pay off only when work can run side by side. The tasks are chosen to cover the cases where it should, where it might, and where it should not.

| Kind | Count | What it is | Should a swarm help? |
| --- | --- | --- | --- |
| `broad` | 4 | Several independent pieces. | Yes. |
| `coupled` | 3 | Pieces that share an interface which must be agreed before the work is split. | Yes, if the interface is agreed first. The likely failure is a mismatch between seats. |
| `serial` | 3 | Each step needs the one before it. | No. A swarm here is a cost with no gain. |
| `tiny` | 2 | A few lines in one or two files. | No. Overkill. |

Each `task.json` carries `swarm_should_help` and one sentence why. The prediction is written down before any run, so a result can contradict it.

| Task | Kind | Language | What it is |
| --- | --- | --- | --- |
| `01-textkit` | broad | Python | six independent text modules |
| `02-cmdkit` | broad | Node | six commands in six files |
| `03-nodelibs` | broad | Node | four separate libraries |
| `04-sixbugs` | broad | Python | six unrelated bugs |
| `05-calc` | coupled | Python | lexer, parser, evaluator with agreed token and tree shapes |
| `06-mdlite` | coupled | Node | block parser, inline parser, tables |
| `07-ledger` | coupled | Python | transaction parser, amount rules, reports |
| `08-chase` | serial | Python | bugs that appear one after another |
| `09-refactor` | serial | Node | integer cents through money, tax, discount, shipping |
| `10-bundler` | serial | Node | bugs that appear one after another in one pipeline |
| `11-wordfreq` | tiny | Python | two small functions in one file |
| `12-todo-flags` | tiny | Node | one small file, three connected changes |

A task directory holds:

- `prompt.md`: the task, exactly as the agent gets it. It fixes the public interface (files, names, signatures, output formats) so that two honest solutions both pass.
- `repo/`: the starting files. The runner copies them to a fresh directory, runs `git init` and makes one commit.
- `hidden/hidden_tests/`: the acceptance tests. The agent never sees them. The runner copies them in after omp has exited.
- `solution/`: a reference solution, laid over `repo/`. It exists only to prove the hidden tests can pass.
- `task.json`: `title`, `kind`, `language`, `check`, `swarm_should_help`, `why`.

## How to run

```sh
python3 eval/verify.py
python3 eval/run.py --model PROVIDER/MODEL --tasks 11-wordfreq,01-textkit --modes single,swarm \
    --max-cost 2.0 --max-time 20m --out results
python3 eval/label.py results --judge PROVIDER/JUDGE
python3 eval/report.py results
```

`run.py` flags:

- `--model`: the one model for the coordinator, every seat and every helper agent. Required.
- `--tasks`: comma list of task directory names. Default: all twelve.
- `--modes`: `single`, `swarm` or both. Default: both.
- `--max-cost`: USD per omp process. Default 2.0. When you give it, swarm mode also sends it as `swarm confirm --budget`.
- `--max-time`: `600`, `10m` or `1h`. Default `20m`. The runner kills omp one minute after it.
- `--out`: where records go. Default `eval/results/`, which git ignores.

The runner writes an omp config overlay for each run (`omp-eval.yml`). It turns the advisor off and subagent auto-parallel off. It sets every model role and every agent override on this machine to `--model`, so a swarm cannot quietly use a stronger model than the single run. It loads no MCP server, and it passes no context files or rules.

Layout under `--out`:

```
TASK/MODE/result.json    the record
TASK/MODE/omp.jsonl      omp's JSON event stream
TASK/MODE/omp.err        omp's stderr
TASK/MODE/check.txt      the hidden tests' output
TASK/MODE/work/          the scratch git repository the agent worked in
TASK/MODE/sessions/      omp's session files, where the cost is summed
TASK/MODE/swarm-home/    SWARM_HOME for the run, so its tape is isolated
swarm mode also:
TASK/MODE/tape.jsonl, status.json, confirm.json, report.md (when `swarm report` exists)
TASK/MODE/labels.json    written by label.py
```

### Single mode

omp runs with `-p --mode json`, `--auto-approve`, `--wait-async`, `--max-time`, `--max-cost`, no extensions, no skills and the tools `read, bash, edit, write, grep, glob, todo, ast_edit`. It has no `task` tool, so it cannot start subagents. The prompt is `prompt.md`.

### Swarm mode

The runner opens the tape as `/swarm` does (`swarm plan --new --goal TITLE` in the scratch directory), then starts omp with the skill `swarm` and the prompt `/swarm` sends: `Run this task as a swarm if it is worth one. Read skill://swarm first and follow it from its step 0. If the task is not worth a swarm, say why, close the tape and do the work yourself. If it is: plan, offer, wait for my confirmation in the panel, then start the seats.`, a blank line, and `Task: ` plus `prompt.md`. A coordinator that declines never reaches pre-flight; the record shows it as `preflight_seen: false`, and the hidden tests still decide the result.

While omp runs, the runner plays the user. Every two seconds it reads `swarm status --json`. When the phase is `pre-flight` it runs `swarm confirm --all`, with `--budget` when `--max-cost` was given, and counts one intervention if the command succeeds. It accepts the cast as offered. It never raises a spent budget. `swarm confirm` refuses inside an agent's shell, so the runner removes `AGENT`, `AI_AGENT`, `CLAUDECODE`, `OMPCODE` and the like from that command's environment.

The runner survives omp running out of time or money, a swarm that never reaches pre-flight, and a tape that is never closed. Those show in `stopped` (`completed`, `max-cost`, `max-time`, `killed`, `error`), `preflight_seen` and `tape_closed`.

### Labels

`label.py` takes each failed swarm run with no `labels.json` yet. It asks a judge model, through omp with no tools and no extensions, for zero or more failure modes from `mast.md`. Each label carries one sentence of evidence. The script checks that the sentence appears word for word in the run's record or in the check output, and that each code exists. The answer must be one strict JSON object. A bad answer gets one retry. `mast.md` is the failure taxonomy of Cemri et al., arXiv 2503.13657: 3 categories, 14 modes.

### Report

`report.py` prints one row per task and then pass rate, median time and total cost per mode and per kind.

## What it costs

One full pass is 24 runs. The ceiling is `--max-cost` per omp process: at the default of $2.00 that is at most about $48. A swarm pays for the coordinator and for every seat, and costs more than the single run on any task it cannot split.

What was measured so far, one run per cell, all on 2026-12-06. Read it as a check that the runner works, not as a result:

| Task | Kind | Model | Single | Swarm |
| --- | --- | --- | --- | --- |
| `11-wordfreq` | tiny | `opencode-go/deepseek-v4.1-flash` for everything | pass, 24 s, $0.003 | pass, 5 min 20 s, $0.038, 3 seats |
| `03-nodelibs` | broad | the same | pass, 11 min 02 s, $0.057 | pass, 12 min 01 s, $0.143, 4 of 5 seats done when the 12 minute limit stopped it |
| `05-calc` | coupled | `anthropic/claude-opus-5-5`; in the swarm it was the coordinator only | pass, 3 min 18 s, $0.74 | pass, 21 min 56 s, $1.56, 5 seats |

The `05-calc` swarm was not run by `run.py`. It was run by hand through `/swarm` in a Tern window, and its seats were three cheaper profiles the coordinator picked, two of them on a slow free model. So that row compares one strong agent with a strong coordinator over cheap seats, which is how a swarm is used in practice, and not the same model on both sides.

In all three, the swarm passed, cost more and was not faster. The tiny task should not have been a swarm at all: the prompt at the time told the coordinator to plan before it had decided, and it was reworded afterwards to the one above. In the coupled task the coordinator wrote the shared types itself and recorded twelve decisions before any seat started, and no seat's work had to be redone; the time went to the two seats on the slow model (10 and 18 minutes). The tape's `spent_usd` and omp's `cost_usd` agreed within 3% in both `run.py` swarm runs ($0.036 against $0.038, $0.141 against $0.143). One judge call on a short made-up record cost $0.004.

## How the tasks were verified

`python3 eval/verify.py` runs, for every task:

1. The metadata check: every `task.json` field present with the right type, `kind` and `language` known, the check command runs `hidden_tests`.
2. The layout check: `repo/`, `hidden/` and `solution/` are not empty, hidden files sit only under `hidden_tests/`, and none of them leaks into `repo/` or `solution/`.
3. The hidden tests on `repo/` plus `hidden/`: they must fail, and finish in under 20 seconds.
4. The hidden tests on `repo/` plus `solution/` plus `hidden/`: they must pass, twice in a row, each under 20 seconds.

The tests exercise behaviour through the interface in `prompt.md` only. They use no network, no clock and no randomness. Each ran in its own copy under the system temp directory, so no test left files behind.

What is not verified: that a strong agent needs 3 to 15 minutes on each task. The sizes were chosen for that. Only `11-wordfreq` has been run by an agent, and it is the smallest.

## Limits

- One run per cell is an anecdote. Models vary from run to run, and a single pass or fail says almost nothing. A swarm also varies in how it splits the work.
- Pass or fail on one task needs repeats. With 10 runs per mode, only a large gap shows: about 8 of 10 against 2 of 10, or 10 of 10 against 5 of 10, at the usual 5% level. Smaller gaps are noise.
- A claim about a kind (`broad` and so on) is stronger than a claim about a task, but it still needs repeats. With 3 or 4 tasks per kind, 5 repeats of each gives 15 to 20 runs per cell, enough to see a gap of about 40 points.
- A claim of a 30-point gap in pass rate (50% against 80%) needs about 40 runs per mode, by the usual two-proportion formula. Treat these numbers as approximations.
- Time and cost medians need at least 10 runs per cell to mean anything. Both are heavy-tailed: one runaway run moves a mean a lot, which is why the report gives medians for time.
- The swarm mode run keeps the extensions, the `swarm` skill and the default tool set, because the swarm needs them. Single mode strips extensions and skills. The two modes therefore differ in more than the swarm.
- The simulated user accepts the offered cast without changing it. A real user may choose models differently.
- Twelve tasks, all small and synthetic, with one hidden test suite each. Pass says the tests passed, not that the code is good. The tasks do not measure large codebases.
- The failure labels come from one model reading a record, with evidence checked only for being quoted. They are hypotheses to read, not data. The paper's kappa of 0.88 is for human annotators, not for this judge.
- The seats run on `--model`, the same model as the coordinator, so that the comparison is the swarm against one agent and nothing else. A real swarm casts cheaper models on the seats; this eval does not measure that.
