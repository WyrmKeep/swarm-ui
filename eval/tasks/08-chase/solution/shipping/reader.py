import csv

REQUIRED_COLUMNS = ("order_id", "placed", "customer", "sku", "qty", "unit_cents")
ENCODING = "utf-8-sig"


class ReaderError(Exception):
    pass


def read_rows(path):
    with open(path, newline="", encoding=ENCODING) as handle:
        reader = csv.DictReader(handle)
        names = reader.fieldnames or []
        for column in REQUIRED_COLUMNS:
            if column not in names:
                raise ReaderError(f"missing column {column}")
        return list(reader)
