import datetime
import re

from shipping.model import Line

WHOLE_NUMBER = re.compile(r"^[0-9]+$")
PLACED = re.compile(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})(?:T(?:[01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9])?$")
TEXT_COLUMNS = ("order_id", "customer", "sku")
MINIMUM_QUANTITY = 1


def parse_placed(text):
    found = PLACED.match(text)
    if not found:
        return None
    try:
        return datetime.date(int(found.group(1)), int(found.group(2)), int(found.group(3)))
    except ValueError:
        return None


def field(row, name):
    return (row.get(name) or "").strip()


def clean_rows(rows):
    lines = []
    skipped = 0
    for row in rows:
        texts = [field(row, name) for name in TEXT_COLUMNS]
        placed = parse_placed(field(row, "placed"))
        qty = field(row, "qty")
        unit = field(row, "unit_cents")
        valid = (
            all(texts)
            and placed is not None
            and WHOLE_NUMBER.match(qty)
            and WHOLE_NUMBER.match(unit)
            and int(qty) >= MINIMUM_QUANTITY
        )
        if not valid:
            skipped += 1
            continue
        lines.append(Line(texts[0], placed, texts[1], texts[2], int(qty), int(unit)))
    return lines, skipped
