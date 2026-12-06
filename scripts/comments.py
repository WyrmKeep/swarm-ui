import re
import subprocess
import sys
from pathlib import Path

QUOTED = {
    "c": re.compile(r'"(?:\\.|[^"\\])*"|`(?:\\.|[^`\\])*`', re.S),
    "py": re.compile(r'"""(?:\\.|[^\\])*?"""|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'', re.S),
    "none": re.compile(r"(?!)"),
}
LEADING = re.compile(r"^\s*#(?!!)", re.M)
RULES = {
    ".rs": ("c", re.compile(r"//|/\*")),
    ".ts": ("c", re.compile(r"//|/\*")),
    ".css": ("none", re.compile(r"/\*")),
    ".py": ("py", re.compile(r"#")),
    ".luau": ("c", re.compile(r"--")),
    ".lean": ("c", re.compile(r"--|/-")),
    ".tla": ("c", re.compile(r"\\\*|\(\*")),
    ".cfg": ("none", re.compile(r"\\\*|\(\*")),
    ".sh": ("none", LEADING),
    ".toml": ("none", LEADING),
    ".yml": ("none", LEADING),
    ".yaml": ("none", LEADING),
}
NAMED = {"lean-toolchain": ("none", LEADING), ".gitignore": ("none", LEADING)}
FRAME = re.compile(r"^-{4,} MODULE \w+ -{4,}$|^={4,}$", re.M)


def found(path):
    rule = RULES.get(path.suffix) or NAMED.get(path.name)
    if rule is None:
        return []
    quoted, comment = rule
    text = path.read_text(errors="replace")
    if path.suffix == ".tla":
        text = FRAME.sub("", text)
    bare = QUOTED[quoted].sub(lambda match: " " * len(match.group()), text)
    return [bare.count("\n", 0, hit.start()) + 1 for hit in comment.finditer(bare)]


def main():
    tracked = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split("\n")
    hits = [
        f"{name}:{line}"
        for name in tracked
        if name and Path(name).is_file()
        for line in found(Path(name))
    ]
    print("\n".join(hits) if hits else "no comments")
    sys.exit(1 if hits else 0)


main()
