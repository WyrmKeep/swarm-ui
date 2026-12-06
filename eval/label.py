import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from common import NO_MCP_SERVER, PARENT_SESSION_VARS, ROOT, TERMINATE_GRACE_SECONDS, load_task, read_json, write_json

MAST_PATH = ROOT / "mast.md"
MODE = "swarm"
LABELS_FILE = "labels.json"
JUDGE_MAX_COST_USD = 0.25
JUDGE_MAX_SECONDS = 300
ATTEMPTS = 2
MAX_RECORD_CHARS = 24000
MAX_CHECK_CHARS = 6000
MAX_EVENT_CHARS = 400
MAX_REJECTED_CHARS = 2000
CUT_MARK = "\n[... {} characters cut ...]\n"
ROW = re.compile(r"^\| (FM-\d\.\d) \| ([^|]+) \|", re.M)
HIDDEN_EVENTS = ("note",)
JUDGE_FLAGS = (
    "-p",
    "--mode",
    "json",
    "--no-session",
    "--no-tools",
    "--no-extensions",
    "--no-skills",
    "--no-lsp",
    "--no-pty",
    "--no-title",
    "--no-context-files",
    "--no-rules",
    "--only-mcp",
    NO_MCP_SERVER,
)
INSTRUCTIONS = """You label one failed run of a coding swarm with the failure modes of the MAST taxonomy above.
A swarm is a coordinator and several seats (subagents) working on one task. The run failed: the hidden tests did not pass.

Give zero or more failure modes that the record shows. Each label has two fields:
- "code": a code from the taxonomy, such as "FM-2.4".
- "evidence": one sentence copied word for word from the run record or the check output, the sentence that shows the failure mode.

Give a label only when its evidence shows it. If the record shows no failure mode, give an empty list. Give each code at most once.
Answer with one JSON object and nothing else, no code fence, in this shape:
{"labels": [{"code": "FM-1.1", "evidence": "..."}]}"""


def taxonomy():
    return {code: name.strip() for code, name in ROW.findall(MAST_PATH.read_text())}


def clip(text, limit):
    if len(text) <= limit:
        return text
    head = limit // 2
    tail = limit - head
    return text[:head] + CUT_MARK.format(len(text) - limit) + text[len(text) - tail :]


def render_event(line):
    try:
        entry = json.loads(line)
    except ValueError:
        return None
    event = entry.get("e") or {}
    kind = next(iter(event), None)
    if kind is None or kind in HIDDEN_EVENTS:
        return None
    return clip(f"{entry.get('by', '?')} {kind}: {json.dumps(event[kind], sort_keys=True)}", MAX_EVENT_CHARS)


def tape_text(path):
    lines = (render_event(line) for line in Path(path).read_text(errors="replace").splitlines())
    return "\n".join(line for line in lines if line)


def run_record(run_dir):
    result = read_json(run_dir / "result.json")
    outcome = {key: result.get(key) for key in ("stopped", "omp_exit", "interventions", "preflight_seen", "tape_closed", "seats_planned", "seats_done", "seats_failed")}
    parts = ["Outcome: " + json.dumps(outcome, sort_keys=True)]
    report = run_dir / "report.md"
    if report.is_file():
        parts.append(report.read_text(errors="replace"))
    else:
        status = run_dir / "status.json"
        if status.is_file():
            parts.append("Status: " + json.dumps(read_json(status), sort_keys=True))
        tape = run_dir / "tape.jsonl"
        if tape.is_file():
            parts.append("Posts and events:\n" + tape_text(tape))
    return clip("\n\n".join(parts), MAX_RECORD_CHARS)


def build_prompt(task, record, check):
    return (
        f"# MAST taxonomy\n\n{MAST_PATH.read_text()}\n\n"
        f"# Task the swarm was given\n\n{task['prompt']}\n\n"
        f"# Run record\n\n{record}\n\n"
        f"# Check output (hidden tests run after the swarm stopped)\n\n{check}\n\n"
        f"# What to do\n\n{INSTRUCTIONS}\n"
    )


def judge_command(args, overlay_path):
    return [
        args.omp,
        *JUDGE_FLAGS,
        "--model",
        args.judge,
        "--max-cost",
        f"{args.max_cost:.6f}",
        "--max-time",
        str(JUDGE_MAX_SECONDS),
        "--config",
        str(overlay_path),
    ]


def read_stream(stdout):
    text = ""
    cost = 0.0
    for line in stdout.splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        message = entry.get("message") if entry.get("type") == "message_end" else None
        if message and message.get("role") == "assistant":
            cost += ((message.get("usage") or {}).get("cost") or {}).get("total", 0.0)
            blocks = [block.get("text", "") for block in message.get("content", []) if block.get("type") == "text"]
            text = "".join(blocks)
    return text, cost


def ask_judge(args, overlay_path, prompt):
    done = subprocess.run(
        judge_command(args, overlay_path),
        input=prompt,
        capture_output=True,
        text=True,
        errors="replace",
        timeout=JUDGE_MAX_SECONDS + TERMINATE_GRACE_SECONDS,
        env={name: value for name, value in os.environ.items() if name not in PARENT_SESSION_VARS},
    )
    if done.returncode != 0:
        raise RuntimeError(f"omp exited {done.returncode}: {done.stderr.strip()[-400:]}")
    return read_stream(done.stdout)


def squash(text):
    return " ".join(text.split())


def parse_answer(answer, codes, haystack):
    try:
        value = json.loads(answer.strip())
    except ValueError as problem:
        raise ValueError(f"the answer is not valid JSON ({problem})")
    if not isinstance(value, dict) or set(value) != {"labels"} or not isinstance(value["labels"], list):
        raise ValueError('the answer must be one JSON object with the single key "labels", a list')
    seen = set()
    for entry in value["labels"]:
        if not isinstance(entry, dict) or set(entry) != {"code", "evidence"}:
            raise ValueError('each label must be an object with exactly "code" and "evidence"')
        if entry["code"] not in codes:
            raise ValueError(f"{entry['code']!r} is not a code of the taxonomy")
        if entry["code"] in seen:
            raise ValueError(f"{entry['code']} is given twice")
        seen.add(entry["code"])
        if not isinstance(entry["evidence"], str) or not squash(entry["evidence"]):
            raise ValueError(f"{entry['code']} has no evidence")
        if squash(entry["evidence"]) not in haystack:
            raise ValueError(f"the evidence for {entry['code']} is not quoted from the record or the check output")
    return value["labels"]


def label_run(args, overlay_path, codes, run_dir):
    result = read_json(run_dir / "result.json")
    task = load_task(result["task"])
    record = run_record(run_dir)
    check_path = run_dir / "check.txt"
    check = clip(check_path.read_text(errors="replace"), MAX_CHECK_CHARS) if check_path.is_file() else ""
    prompt = build_prompt(task, record, check)
    haystack = squash(record + "\n" + check)
    cost = 0.0
    rejected = ""
    for attempt in range(1, ATTEMPTS + 1):
        answer, spent = ask_judge(args, overlay_path, prompt + rejected)
        cost += spent
        try:
            labels = parse_answer(answer, codes, haystack)
        except ValueError as problem:
            rejected = (
                f"\n# Your previous answer was rejected\n\n{clip(answer, MAX_REJECTED_CHARS)}\n\n"
                f"Reason: {problem}. Answer again with only the JSON object.\n"
            )
            last = str(problem)
            continue
        found = [{"code": entry["code"], "name": codes[entry["code"]], "evidence": entry["evidence"]} for entry in labels]
        write_json(run_dir / LABELS_FILE, {"judge": args.judge, "attempts": attempt, "cost_usd": cost, "labels": found})
        return found
    raise RuntimeError(f"no valid answer after {ATTEMPTS} attempts: {last}")


def failed_swarm_runs(results, force):
    runs = []
    for path in sorted(Path(results).glob(f"*/{MODE}/result.json")):
        if read_json(path)["passed"]:
            continue
        if (path.parent / LABELS_FILE).is_file() and not force:
            continue
        runs.append(path.parent)
    return runs


def main(argv):
    parser = argparse.ArgumentParser(description="Label failed swarm runs with the MAST failure modes")
    parser.add_argument("results", type=Path)
    parser.add_argument("--judge", required=True)
    parser.add_argument("--max-cost", type=float, default=JUDGE_MAX_COST_USD)
    parser.add_argument("--omp", default="omp")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args(argv)
    codes = taxonomy()
    runs = failed_swarm_runs(args.results, args.force)
    problems = 0
    with tempfile.TemporaryDirectory() as scratch:
        overlay_path = Path(scratch) / "judge.yml"
        overlay_path.write_text(json.dumps({"advisor": {"enabled": False}, "task": {"autoParallel": "off"}}))
        for run_dir in runs:
            try:
                found = label_run(args, overlay_path, codes, run_dir)
            except (RuntimeError, subprocess.TimeoutExpired, OSError) as problem:
                problems += 1
                print(f"{run_dir.parent.name}: {problem}", file=sys.stderr)
                continue
            print(f"{run_dir.parent.name}: {', '.join(entry['code'] for entry in found) or 'none'}")
    print(f"{len(runs) - problems} of {len(runs)} failed swarm runs labelled")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main(sys.argv[1:])
