import argparse
import statistics
import sys
from pathlib import Path

from common import KIND_COUNTS, read_json

MODES = ("single", "swarm")
SECONDS_PER_MINUTE = 60
COST_DIGITS = 4
PERCENT = 100
EMPTY = "-"
PASS_WORD = "pass"
FAIL_WORD = "FAIL"


def load_runs(results):
    runs = {}
    for path in sorted(Path(results).glob("*/*/result.json")):
        record = read_json(path)
        labels_path = path.parent / "labels.json"
        record["labels"] = [entry["code"] for entry in read_json(labels_path)["labels"]] if labels_path.is_file() else None
        runs[(record["task"], record["mode"])] = record
    return runs


def format_time(seconds):
    whole = round(seconds)
    return f"{whole // SECONDS_PER_MINUTE}m{whole % SECONDS_PER_MINUTE:02d}s"


def format_cost(usd):
    return EMPTY if usd is None else f"${usd:.{COST_DIGITS}f}"


def verdict(record):
    return PASS_WORD if record["passed"] else f"{FAIL_WORD} ({record['stopped']})"


def seats_cell(record):
    planned = record.get("seats_planned")
    if planned is None:
        return EMPTY
    failed = record.get("seats_failed") or 0
    tail = f", {failed} failed" if failed else ""
    return f"{record.get('seats_done') or 0}/{planned}{tail}"


def labels_cell(record):
    if record["labels"] is None:
        return EMPTY if record["passed"] else "unlabelled"
    return ", ".join(record["labels"]) or "none"


def single_cells(record):
    if record is None:
        return [EMPTY] * 3
    return [verdict(record), format_time(record["wall_seconds"]), format_cost(record["cost_usd"])]


def swarm_cells(record):
    if record is None:
        return [EMPTY] * 7
    return [
        verdict(record),
        format_time(record["wall_seconds"]),
        format_cost(record["cost_usd"]),
        format_cost(record.get("spent_usd")),
        str(record.get("interventions", EMPTY)),
        seats_cell(record),
        labels_cell(record),
    ]


def table(header, rows):
    lines = ["| " + " | ".join(header) + " |", "|" + "|".join(" --- " for _ in header) + "|"]
    lines += ["| " + " | ".join(row) + " |" for row in rows]
    return "\n".join(lines)


def rate(records):
    passed = sum(1 for record in records if record["passed"])
    return f"{passed}/{len(records)} ({PERCENT * passed / len(records):.0f}%)"


def total_row(label, mode, records):
    if not records:
        return [label, mode, "0", EMPTY, EMPTY, EMPTY]
    median = statistics.median(record["wall_seconds"] for record in records)
    cost = sum(record["cost_usd"] for record in records)
    return [label, mode, str(len(records)), rate(records), format_time(median), format_cost(cost)]


def task_rows(runs):
    names = sorted({task for task, _ in runs})
    rows = []
    for name in names:
        single, swarm = runs.get((name, "single")), runs.get((name, "swarm"))
        kind = (single or swarm)["kind"]
        rows.append([name, kind, *single_cells(single), *swarm_cells(swarm)])
    return rows


def total_rows(runs):
    rows = []
    for mode in MODES:
        rows.append(total_row("all", mode, [record for (_, m), record in runs.items() if m == mode]))
    for kind in KIND_COUNTS:
        for mode in MODES:
            chosen = [record for (_, m), record in runs.items() if m == mode and record["kind"] == kind]
            if chosen:
                rows.append(total_row(kind, mode, chosen))
    return rows


def main(argv):
    parser = argparse.ArgumentParser(description="Markdown table of an eval results directory")
    parser.add_argument("results", type=Path)
    runs = load_runs(parser.parse_args(argv).results)
    if not runs:
        sys.exit("no result.json found under that directory")
    models = sorted({record["model"] for record in runs.values()})
    print(f"Model: {', '.join(models)}\n")
    header = ["task", "kind", "single", "time", "cost", "swarm", "time", "cost", "spent", "interventions", "seats", "labels"]
    print(table(header, task_rows(runs)))
    print()
    print(table(["scope", "mode", "runs", "pass rate", "median time", "total cost"], total_rows(runs)))


if __name__ == "__main__":
    main(sys.argv[1:])
