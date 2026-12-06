import re

UNITS = (("w", 604800), ("d", 86400), ("h", 3600), ("m", 60), ("s", 1))
SECONDS = dict(UNITS)
WHOLE = re.compile(r"(?:\d+[wdhms])+")
GROUP = re.compile(r"(\d+)([wdhms])")


def parse_duration(text):
    text = text.strip()
    if not WHOLE.fullmatch(text):
        raise ValueError(f"not a duration: {text!r}")
    order = [name for name, _ in UNITS]
    seen = []
    total = 0
    for digits, unit in GROUP.findall(text):
        seen.append(unit)
        total += int(digits) * SECONDS[unit]
    if seen != sorted(set(seen), key=order.index):
        raise ValueError(f"units must be unique and in descending order: {text!r}")
    return total


def format_duration(seconds):
    if seconds < 0:
        raise ValueError("duration cannot be negative")
    if seconds == 0:
        return "0s"
    parts = []
    for name, size in UNITS:
        count, seconds = divmod(seconds, size)
        if count:
            parts.append(f"{count}{name}")
    return "".join(parts)
