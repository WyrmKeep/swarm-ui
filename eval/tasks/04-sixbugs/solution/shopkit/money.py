CENTS_PER_DOLLAR = 100
MIN_PARTS = 1


def format_price(cents):
    sign = "-" if cents < 0 else ""
    dollars, remainder = divmod(abs(cents), CENTS_PER_DOLLAR)
    return f"{sign}${dollars:,}.{remainder:02d}"


def split_evenly(cents, parts):
    if parts < MIN_PARTS:
        raise ValueError("parts must be at least 1")
    sign = -1 if cents < 0 else 1
    share, extra = divmod(abs(cents), parts)
    return [sign * (share + (1 if index < extra else 0)) for index in range(parts)]
