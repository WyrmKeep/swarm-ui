UNITS = ("B", "KiB", "MiB", "GiB", "TiB", "PiB")
STEP = 1024


def human_size(n):
    if n < 0:
        raise ValueError("size cannot be negative")
    if n < STEP:
        return f"{n} B"
    value = float(n)
    unit = 0
    while value >= STEP and unit < len(UNITS) - 1:
        value /= STEP
        unit += 1
    if f"{value:.1f}" == f"{float(STEP):.1f}" and unit < len(UNITS) - 1:
        value /= STEP
        unit += 1
    return f"{value:.1f} {UNITS[unit]}"
