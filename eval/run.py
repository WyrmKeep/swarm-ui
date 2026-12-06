import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from common import (
    AGENT_MARKS,
    MICROS_PER_USD,
    NO_MCP_SERVER,
    PARENT_SESSION_VARS,
    ROOT,
    load_task,
    overlay,
    parse_duration,
    run_check,
    task_names,
    terminate,
    write_json,
)

MODES = ("single", "swarm")
DEFAULT_MAX_COST_USD = 2.0
DEFAULT_MAX_TIME = "20m"
DEFAULT_OUT = ROOT / "results"
POLL_SECONDS = 2.0
KILL_GRACE_SECONDS = 60
COMMAND_TIMEOUT_SECONDS = 30
MAX_CONFIRM_ATTEMPTS = 20
EXIT_MAX_COST = 3
MAX_TIME_SHARE = 0.98
PRE_FLIGHT = "pre-flight"
OVERLAY_NAME = "omp-eval.yml"
HELPER_HOME = "helper-home"
BUNDLED_AGENTS = ("task", "sonic", "scout", "reviewer", "security-reviewer")
SINGLE_TOOLS = "read,bash,edit,write,grep,glob,todo,ast_edit"
SWARM_PROMPT = (
    "Run this task as a swarm if it is worth one. Read skill://swarm first and follow it from "
    "its step 0. If the task is not worth a swarm, say why, close the tape and do the work "
    "yourself. If it is: plan, offer, wait for my confirmation in the panel, then start the seats."
)
GIT_IDENTITY = ("-c", "user.name=eval", "-c", "user.email=eval@example.invalid", "-c", "commit.gpgsign=false")
OMP_FLAGS = (
    "-p",
    "--mode",
    "json",
    "--no-title",
    "--no-lsp",
    "--no-pty",
    "--auto-approve",
    "--wait-async",
    "--no-context-files",
    "--no-rules",
    "--only-mcp",
    NO_MCP_SERVER,
)


def child_env(home, drop=()):
    env = {name: value for name, value in os.environ.items() if name not in drop}
    env["NO_COLOR"] = "1"
    env["SWARM_HOME"] = str(home)
    return env


def command_output(argv, cwd, env):
    try:
        done = subprocess.run(
            argv,
            cwd=cwd,
            env=env,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            errors="replace",
            timeout=COMMAND_TIMEOUT_SECONDS,
        )
    except (OSError, subprocess.TimeoutExpired) as problem:
        return 1, "", str(problem)
    return done.returncode, done.stdout, done.stderr


def configured_keys(omp, key, home):
    code, out, _ = command_output([omp, "config", "get", key, "--json"], ROOT, child_env(home))
    if code != 0:
        return []
    try:
        return list(json.loads(out)["value"])
    except (ValueError, TypeError, KeyError):
        return []


def profile_names(swarm, home):
    code, out, _ = command_output([swarm, "profiles", "--json"], ROOT, child_env(home))
    if code != 0:
        return []
    try:
        return [entry["name"] for entry in json.loads(out) if "name" in entry]
    except (ValueError, TypeError, KeyError):
        return []


def pinned_models(args):
    home = args.out / HELPER_HOME
    home.mkdir(parents=True, exist_ok=True)
    agents = set(BUNDLED_AGENTS) | set(configured_keys(args.omp, "task.agentModelOverrides", home))
    if "swarm" in args.modes:
        agents |= set(profile_names(args.swarm, home))
    roles = set(configured_keys(args.omp, "modelRoles", home))
    return {
        "modelRoles": {name: args.model for name in sorted(roles)},
        "task": {
            "autoParallel": "off",
            "agentModelOverrides": {name: args.model for name in sorted(agents)},
        },
        "advisor": {"enabled": False},
    }


def write_overlay(path, pinned):
    Path(path).write_text(json.dumps(pinned, indent=2) + "\n")


def prepare_workdir(task, work):
    work.mkdir(parents=True)
    overlay(task["path"] / "repo", work)
    for argv in (["git", "init", "-q"], ["git", *GIT_IDENTITY, "add", "-A"], ["git", *GIT_IDENTITY, "commit", "-q", "-m", "start"]):
        subprocess.run(argv, cwd=work, check=True, stdin=subprocess.DEVNULL, capture_output=True)


def omp_command(args, mode, task, overlay_path, sessions):
    command = [args.omp, *OMP_FLAGS, "--model", args.model, "--max-time", str(parse_duration(args.max_time))]
    command += ["--max-cost", f"{args.max_cost:.6f}", "--session-dir", str(sessions), "--config", str(overlay_path)]
    if mode == "single":
        command += ["--no-extensions", "--no-skills", "--tools", SINGLE_TOOLS]
        prompt = task["prompt"]
    else:
        command += ["--skills", "swarm"]
        prompt = f"{SWARM_PROMPT}\n\nTask: {task['prompt']}"
    return command + ["--", prompt]


class SwarmWatcher:
    def __init__(self, swarm, work, home, budget):
        self.swarm = swarm
        self.work = work
        self.env = child_env(home)
        self.confirm_env = child_env(home, drop=AGENT_MARKS)
        self.budget = budget
        self.interventions = 0
        self.attempts = 0
        self.preflight_seen = False
        self.last_status = None
        self.confirm_log = []

    def status(self):
        code, out, _ = command_output([self.swarm, "status", "--json"], self.work, self.env)
        if code != 0:
            return None
        try:
            return json.loads(out)
        except ValueError:
            return None

    def confirm(self):
        argv = [self.swarm, "confirm", "--all"]
        if self.budget is not None:
            argv += ["--budget", f"{self.budget:.6f}"]
        code, out, err = command_output(argv, self.work, self.confirm_env)
        self.attempts += 1
        self.confirm_log.append({"exit": code, "stdout": out.strip(), "stderr": err.strip()})
        if code == 0:
            self.interventions += 1

    def tick(self):
        status = self.status()
        if status is None:
            return
        self.last_status = status
        if status.get("phase") == PRE_FLIGHT:
            self.preflight_seen = True
            if self.attempts < MAX_CONFIRM_ATTEMPTS:
                self.confirm()


def run_omp(command, cwd, env, out_path, err_path, max_seconds, tick):
    started = time.monotonic()
    killed = False
    with open(out_path, "w") as out, open(err_path, "w") as err:
        process = subprocess.Popen(
            command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=err, start_new_session=True
        )
        while process.poll() is None:
            if time.monotonic() - started > max_seconds + KILL_GRACE_SECONDS:
                terminate(process)
                killed = True
                break
            if tick:
                tick()
            time.sleep(POLL_SECONDS)
    return process.returncode, time.monotonic() - started, killed


def entry_cost(entry):
    usage = entry.get("usage") or {}
    return usage.get("cost", {}).get("total", 0.0), usage


def add_tokens(totals, usage):
    for key in ("input", "output", "cacheRead", "cacheWrite", "totalTokens"):
        totals[key] = totals.get(key, 0) + (usage.get(key) or 0)


def session_usage(sessions):
    cost = 0.0
    tokens = {}
    files = 0
    for path in sorted(Path(sessions).rglob("*.jsonl")):
        files += 1
        with open(path, errors="replace") as handle:
            for line in handle:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                if entry.get("type") == "message" and (entry.get("message") or {}).get("role") == "assistant":
                    spent, usage = entry_cost(entry["message"])
                elif entry.get("type") == "model_usage":
                    spent, usage = entry_cost(entry)
                else:
                    continue
                cost += spent
                add_tokens(tokens, usage)
    return {"session_cost_usd": cost, "tokens": tokens, "session_files": files}


def stream_usage(path):
    cost = 0.0
    messages = 0
    with open(path, errors="replace") as handle:
        for line in handle:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            message = entry.get("message") if entry.get("type") == "message_end" else None
            if message and message.get("role") == "assistant":
                cost += entry_cost(message)[0]
                messages += 1
    return {"stream_cost_usd": cost, "stream_messages": messages}


def stop_reason(omp_exit, wall, killed, max_seconds):
    if killed:
        return "killed"
    if omp_exit == 0:
        return "completed"
    if omp_exit == EXIT_MAX_COST:
        return "max-cost"
    if wall >= max_seconds * MAX_TIME_SHARE:
        return "max-time"
    return "error"


def collect_swarm(watcher, swarm, work, home, run_dir):
    env = child_env(home)
    final = watcher.status() or watcher.last_status
    if final is not None:
        write_json(run_dir / "status.json", final)
    code, out, _ = command_output([swarm, "report"], work, env)
    if code == 0 and out.strip():
        (run_dir / "report.md").write_text(out)
    code, out, _ = command_output([swarm, "path"], work, env)
    tape = Path(out.strip()) if code == 0 and out.strip() else None
    if tape is not None and tape.is_file():
        shutil.copyfile(tape, run_dir / "tape.jsonl")
    (run_dir / "confirm.json").write_text(json.dumps(watcher.confirm_log, indent=2) + "\n")
    return final or {}


def swarm_fields(watcher, final):
    tally = final.get("tally") or {}
    spent = final.get("spent")
    return {
        "interventions": watcher.interventions,
        "preflight_seen": watcher.preflight_seen,
        "tape_closed": bool(final) and not final.get("open", True),
        "seats_planned": tally.get("seats", tally.get("planned")),
        "seats_done": tally.get("done"),
        "seats_failed": tally.get("failed"),
        "spent_usd": None if spent is None else spent / MICROS_PER_USD,
        "budget": final.get("budget"),
        "phase": final.get("phase"),
    }


def run_one(args, task, mode, pinned):
    run_dir = args.out / task["name"] / mode
    if run_dir.exists():
        shutil.rmtree(run_dir)
    work = run_dir / "work"
    home = run_dir / "swarm-home"
    sessions = run_dir / "sessions"
    for path in (home, sessions):
        path.mkdir(parents=True)
    prepare_workdir(task, work)
    overlay_path = run_dir / OVERLAY_NAME
    write_overlay(overlay_path, pinned)
    watcher = None
    if mode == "swarm":
        command_output([args.swarm, "plan", "--new", "--goal", task["meta"]["title"]], work, child_env(home))
        budget = args.max_cost if args.max_cost_given else None
        watcher = SwarmWatcher(args.swarm, work, home, budget)
    command = omp_command(args, mode, task, overlay_path, sessions)
    env = child_env(home, drop=PARENT_SESSION_VARS)
    max_seconds = parse_duration(args.max_time)
    omp_exit, wall, killed = run_omp(
        command, work, env, run_dir / "omp.jsonl", run_dir / "omp.err", max_seconds, watcher.tick if watcher else None
    )
    final = collect_swarm(watcher, args.swarm, work, home, run_dir) if watcher else {}
    overlay(task["path"] / "hidden", work)
    check_exit, check_seconds, check_output = run_check(task["meta"]["check"], work)
    (run_dir / "check.txt").write_text(check_output)
    record = {
        "task": task["name"],
        "mode": mode,
        "model": args.model,
        "kind": task["meta"]["kind"],
        "passed": check_exit == 0,
        "check_exit": check_exit,
        "check_seconds": round(check_seconds, 2),
        "wall_seconds": round(wall, 2),
        "omp_exit": omp_exit,
        "stopped": stop_reason(omp_exit, wall, killed, max_seconds),
        "max_cost_usd": args.max_cost,
        "max_seconds": max_seconds,
        **session_usage(sessions),
        **stream_usage(run_dir / "omp.jsonl"),
    }
    record["cost_usd"] = max(record["session_cost_usd"], record["stream_cost_usd"])
    if watcher:
        record.update(swarm_fields(watcher, final))
    write_json(run_dir / "result.json", record)
    return record


def summary_line(record):
    verdict = "pass" if record["passed"] else "FAIL"
    return (
        f"{record['task']:<16}{record['mode']:<8}{verdict:<6}{record['wall_seconds']:>8.1f}s "
        f"${record['cost_usd']:.4f}  {record['stopped']}"
    )


def parse_args(argv):
    parser = argparse.ArgumentParser(description="Run eval tasks through omp and score them with the hidden tests")
    parser.add_argument("--model", required=True)
    parser.add_argument("--tasks", default="")
    parser.add_argument("--modes", default=",".join(MODES))
    parser.add_argument("--max-cost", type=float, default=None)
    parser.add_argument("--max-time", default=DEFAULT_MAX_TIME)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--omp", default="omp")
    parser.add_argument("--swarm", default="swarm")
    args = parser.parse_args(argv)
    args.max_cost_given = args.max_cost is not None
    if args.max_cost is None:
        args.max_cost = DEFAULT_MAX_COST_USD
    args.out = args.out.resolve()
    args.modes = [mode for mode in args.modes.split(",") if mode]
    args.tasks = [name for name in args.tasks.split(",") if name] or task_names()
    unknown = [mode for mode in args.modes if mode not in MODES] + [name for name in args.tasks if name not in task_names()]
    if unknown or args.max_cost <= 0:
        parser.error(f"unknown modes or tasks {unknown}, or a cost that is not positive")
    parse_duration(args.max_time)
    return args


def main(argv):
    args = parse_args(argv)
    pinned = pinned_models(args)
    for name in args.tasks:
        task = load_task(name)
        for mode in args.modes:
            print(summary_line(run_one(args, task, mode, pinned)), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
