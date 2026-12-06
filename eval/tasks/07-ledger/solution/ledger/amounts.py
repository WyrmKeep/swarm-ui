import re
from decimal import Decimal

AMOUNT_PATTERN = re.compile(r"^(-?\d+(?:\.\d+)?) ([A-Za-z]{1,8})$")
DECIMAL_POINT = "."


def decimals_of(text):
    return len(text.partition(DECIMAL_POINT)[2])


def format_number(value, decimals):
    if value == 0:
        value = abs(value)
    return f"{value:.{decimals}f}"


def parse_amount(text):
    found = AMOUNT_PATTERN.match(text)
    if not found:
        return None
    return Decimal(found.group(1)), found.group(2), decimals_of(found.group(1))
