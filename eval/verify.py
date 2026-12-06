import argparse
import sys
import tempfile
from collections import Counter
from pathlib import Path

from common import (
    CHECK_SECONDS_LIMIT,
    HIDDEN_DIR,
    KIND_COUNTS,
    LANGUAGES,
    TASK_FIELDS,
    load_task,
    overlay,
    run_check,
    task_names,
)

SOLVED_RUNS = 2
OUTPUT_TAIL_LINES = 40
PASS_WORD = "ok"
FAIL_WORD = "FAIL"


def files_under(root):
    return sorted(path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file())


def metadata_problems(task):
    meta = task["meta"]
    problems = []
    for field, kind in TASK_FIELDS.items():
        if field not in meta:
            problems.append(f"task.json has no {field}")
        elif not isinstance(meta[field], kind):
            problems.append(f"task.json {field} is not {kind.__name__}")
    extra = set(meta) - set(TASK_FIELDS)
    if extra:
        problems.append(f"task.json has unknown fields {sorted(extra)}")
    if meta.get("kind") not in KIND_COUNTS:
        problems.append(f"kind {meta.get('kind')!r} is not one of {sorted(KIND_COUNTS)}")
    if meta.get("language") not in LANGUAGES:
        problems.append(f"language {meta.get('language')!r} is not one of {LANGUAGES}")
    if HIDDEN_DIR not in meta.get("check", ""):
        problems.append(f"check does not run {HIDDEN_DIR}")
    if not task["prompt"].strip():
        problems.append("prompt.md is empty")
    return problems


def layout_problems(task):
    path = task["path"]
    problems = []
    parts = {name: path / name for name in ("repo", "hidden", "solution")}
    for name, part in parts.items():
        if not part.is_dir() or not files_under(part):
            problems.append(f"{name}/ is missing or empty")
    if problems:
        return problems
    hidden = files_under(parts["hidden"])
    outside = [name for name in hidden if not name.startswith(HIDDEN_DIR + "/")]
    if outside:
        problems.append(f"hidden/ files outside {HIDDEN_DIR}/: {outside}")
    for name in ("repo", "solution"):
        leaked = sorted(set(hidden) & set(files_under(parts[name])))
        if leaked:
            problems.append(f"{name}/ holds hidden files {leaked}")
    return problems


def tail(output):
    return "\n".join(output.splitlines()[-OUTPUT_TAIL_LINES:])


def behaviour_problems(task):
    path = task["path"]
    check = task["meta"]["check"]
    problems = []
    notes = {}
    with tempfile.TemporaryDirectory() as scratch:
        start = Path(scratch) / "start"
        start.mkdir()
        overlay(path / "repo", start)
        overlay(path / "hidden", start)
        code, seconds, output = run_check(check, start)
        notes["start"] = f"exit {code} in {seconds:.1f}s"
        if code == 0:
            problems.append("hidden tests pass on the starting repo")
        if seconds >= CHECK_SECONDS_LIMIT:
            problems.append(f"check on repo/ took {seconds:.1f}s")
        solved = Path(scratch) / "solved"
        solved.mkdir()
        overlay(path / "repo", solved)
        overlay(path / "solution", solved)
        overlay(path / "hidden", solved)
        for attempt in range(SOLVED_RUNS):
            code, seconds, output = run_check(check, solved)
            notes["solution"] = f"exit {code} in {seconds:.1f}s (run {attempt + 1} of {SOLVED_RUNS})"
            if code != 0:
                problems.append(f"hidden tests fail on the solution (run {attempt + 1}):\n{tail(output)}")
                break
            if seconds >= CHECK_SECONDS_LIMIT:
                problems.append(f"check on the solution took {seconds:.1f}s")
    return problems, notes


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tasks", default="")
    wanted = [name for name in parser.parse_args().tasks.split(",") if name]
    names = wanted or task_names()
    tasks = [load_task(name) for name in names]
    failed = 0
    print(f"{'task':<22}{'kind':<9}{'hidden tests on repo':<22}{'hidden tests on solution':<34}result")
    for task in tasks:
        problems = metadata_problems(task) + layout_problems(task)
        notes = {}
        if not problems:
            problems, notes = behaviour_problems(task)
        failed += bool(problems)
        print(
            f"{task['name']:<22}{task['meta'].get('kind', '?'):<9}"
            f"{notes.get('start', '-'):<22}{notes.get('solution', '-'):<34}"
            f"{FAIL_WORD if problems else PASS_WORD}"
        )
        for problem in problems:
            print(f"  - {problem}")
    if not wanted:
        kinds = Counter(task["meta"].get("kind") for task in tasks)
        for kind, count in KIND_COUNTS.items():
            if kinds[kind] != count:
                failed += 1
                print(f"expected {count} {kind} tasks, found {kinds[kind]}")
    print(f"{len(tasks)} tasks, {failed} problems")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
