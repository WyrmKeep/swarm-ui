MAX_ROMAN = 3999
NUMERALS = (
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
)
VALUES = {numeral: value for value, numeral in NUMERALS if len(numeral) == 1}


def to_roman(n):
    if not isinstance(n, int) or isinstance(n, bool) or not 1 <= n <= MAX_ROMAN:
        raise ValueError(f"cannot write {n!r} as a Roman numeral")
    parts = []
    for value, numeral in NUMERALS:
        count, n = divmod(n, value)
        parts.append(numeral * count)
    return "".join(parts)


def from_roman(s):
    if not s or any(char not in VALUES for char in s):
        raise ValueError(f"not a Roman numeral: {s!r}")
    total = 0
    for char, following in zip(s, s[1:] + " "):
        value = VALUES[char]
        total += -value if VALUES.get(following, 0) > value else value
    if not 1 <= total <= MAX_ROMAN or to_roman(total) != s:
        raise ValueError(f"not a Roman numeral: {s!r}")
    return total
