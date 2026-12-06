import datetime
import re
from dataclasses import dataclass, field
from decimal import Decimal

from ledger.amounts import decimals_of, format_number, parse_amount

HEADER = re.compile(r"^(\d{4})-(\d{2})-(\d{2})(?:[ \t]+(.*))?$")
STATUS = re.compile(r"^[*!](?:[ \t]+|$)")
FIELD_GAP = re.compile(r" {2,}|\t")
COMMENT_MARK = ";"
INDENT = " \t"
ACCOUNT_SEPARATOR = ":"
MINIMUM_POSTINGS = 2


@dataclass
class Posting:
    account: str
    amounts: list = field(default_factory=list)
    written: bool = False


@dataclass
class Transaction:
    line: int
    date: datetime.date
    description: str
    postings: list = field(default_factory=list)
    broken: bool = False


@dataclass
class Journal:
    transactions: list
    errors: list
    precision: dict

    @property
    def posting_count(self):
        return sum(len(transaction.postings) for transaction in self.transactions)


def valid_account(account):
    return all(segment and segment == segment.strip() for segment in account.split(ACCOUNT_SEPARATOR))


def parse_header(line):
    found = HEADER.match(line)
    if not found:
        return None, "unrecognised line"
    year, month, day, rest = found.groups()
    try:
        date = datetime.date(int(year), int(month), int(day))
    except ValueError:
        return None, f"invalid date: {year}-{month}-{day}"
    description = (rest or "").strip()
    marked = STATUS.match(description)
    if marked:
        description = description[marked.end() :].strip()
    return (date, description), None


def parse_posting(line):
    parts = FIELD_GAP.split(line.strip(), maxsplit=1)
    account = parts[0]
    if not valid_account(account):
        return None, f"invalid account name: {account}"
    if len(parts) == 1:
        return Posting(account), None
    parsed = parse_amount(parts[1].strip())
    if parsed is None:
        return None, f"invalid amount: {parts[1].strip()}"
    value, commodity, decimals = parsed
    return Posting(account, [(value, commodity, decimals)], True), None


def settle(transaction, errors):
    if transaction.broken:
        return False
    if len(transaction.postings) < MINIMUM_POSTINGS:
        errors.append((transaction.line, "transaction needs at least two postings"))
        return False
    elided = [posting for posting in transaction.postings if not posting.written]
    if len(elided) > 1:
        errors.append((transaction.line, "more than one posting without an amount"))
        return False
    sums = {}
    decimals = {}
    for posting in transaction.postings:
        for value, commodity, places in posting.amounts:
            sums[commodity] = sums.get(commodity, Decimal(0)) + value
            decimals[commodity] = max(decimals.get(commodity, 0), places)
    open_commodities = {commodity: total for commodity, total in sums.items() if total != 0}
    if elided:
        elided[0].amounts = [(-open_commodities[c], c, decimals[c]) for c in sorted(open_commodities)]
        return True
    if open_commodities:
        shown = ", ".join(f"{format_number(open_commodities[c], decimals[c])} {c}" for c in sorted(open_commodities))
        errors.append((transaction.line, f"transaction does not balance: {shown}"))
        return False
    return True


def parse_journal(text):
    transactions = []
    errors = []
    precision = {}
    current = None
    skipping = False

    def close():
        nonlocal current
        if current is not None and settle(current, errors):
            transactions.append(current)
            for posting in current.postings:
                for _, commodity, places in posting.amounts:
                    precision[commodity] = max(precision.get(commodity, 0), places)
        current = None

    for number, raw in enumerate(text.split("\n"), 1):
        line = raw.rstrip("\r")
        stripped = line.strip()
        if not stripped:
            close()
            skipping = False
        elif stripped.startswith(COMMENT_MARK):
            continue
        elif line[0] in INDENT:
            if skipping:
                continue
            if current is None:
                errors.append((number, "posting outside a transaction"))
                continue
            posting, problem = parse_posting(line)
            if problem:
                errors.append((number, problem))
                current.broken = True
            else:
                current.postings.append(posting)
        else:
            close()
            header, problem = parse_header(stripped)
            if problem:
                errors.append((number, problem))
                skipping = True
            else:
                current = Transaction(number, header[0], header[1])
                skipping = False
    close()
    return Journal(transactions, errors, precision)
