import json
import os
import re
import shutil
import signal
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TASKS = ROOT / "tasks"
HIDDEN_DIR = "hidden_tests"
KIND_COUNTS = {"broad": 4, "coupled": 3, "serial": 3, "tiny": 2}
LANGUAGES = ("python", "node")
TASK_FIELDS = {
    "title": str,
    "kind": str,
    "language": str,
    "check": str,
    "swarm_should_help": bool,
    "why": str,
}
CHECK_SECONDS_LIMIT = 20.0
CHECK_TIMEOUT_SECONDS = 60
TIMED_OUT_EXIT = 124
TERMINATE_GRACE_SECONDS = 10
MICROS_PER_USD = 1_000_000
SECONDS_PER_UNIT = {"s": 1, "m": 60, "h": 3600}
DURATION = re.compile(r"^(\d+)([smh]?)$")
COPY_IGNORE = shutil.ignore_patterns("__pycache__", ".pytest_cache", "node_modules", ".git")
NO_MCP_SERVER = "eval-no-mcp-server"
AGENT_MARKS = (
    "AGENT",
    "AI_AGENT",
    "CLAUDECODE",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "OPENCODE",
    "OMPCODE",
)
PARENT_SESSION_VARS = (
    "PI_SESSION_ID",
    "PI_SESSION_FILE",
    "PI_TOOL_CALL_ID",
    "PI_TERMINAL_OWNER_PID",
    "OMP_BASH_SESSION",
)


def parse_duration(text):
    found = DURATION.match(text.strip())
    if not found:
        raise ValueError(f"duration {text!r}: write seconds, or a number with s, m or h")
    return int(found.group(1)) * SECONDS_PER_UNIT[found.group(2) or "s"]


def read_json(path):
    return json.loads(Path(path).read_text())


def write_json(path, value):
    Path(path).write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


def task_names():
    return sorted(path.name for path in TASKS.iterdir() if (path / "task.json").is_file())


def load_task(name):
    path = TASKS / name
    meta = read_json(path / "task.json")
    return {"name": name, "path": path, "meta": meta, "prompt": (path / "prompt.md").read_text()}


def overlay(source, target):
    shutil.copytree(source, target, dirs_exist_ok=True, ignore=COPY_IGNORE)


def terminate(process):
    if process.poll() is not None:
        return
    group = os.getpgid(process.pid)
    os.killpg(group, signal.SIGTERM)
    try:
        process.wait(timeout=TERMINATE_GRACE_SECONDS)
    except subprocess.TimeoutExpired:
        os.killpg(group, signal.SIGKILL)
        process.wait()


def run_check(command, cwd, timeout=CHECK_TIMEOUT_SECONDS):
    started = time.monotonic()
    process = subprocess.Popen(
        ["sh", "-c", command],
        cwd=cwd,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
        start_new_session=True,
        env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"},
    )
    try:
        output, _ = process.communicate(timeout=timeout)
        code = process.returncode
    except subprocess.TimeoutExpired:
        terminate(process)
        output = (process.communicate()[0] or "") + f"\ncheck timed out after {timeout}s\n"
        code = TIMED_OUT_EXIT
    return code, time.monotonic() - started, output
