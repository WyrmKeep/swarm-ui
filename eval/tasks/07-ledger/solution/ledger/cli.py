import datetime
import re

from ledger.journal import parse_journal
from ledger.reports import accounts_report, balance_report, monthly_report, register_report

USAGE = "usage: python -m ledger COMMAND FILE [--from DATE] [--to DATE] [--depth N] [--zero] [TERM...]\n"
EXIT_OK = 0
EXIT_BAD_JOURNAL = 1
EXIT_USAGE = 2

OPTIONS = {
    "balance": {"--from", "--to", "--depth", "--zero"},
    "register": {"--from", "--to"},
    "monthly": {"--from", "--to"},
    "accounts": {"--depth"},
    "check": set(),
}
VALUE_OPTIONS = {"--from", "--to", "--depth"}
DATE_TEXT = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
DEPTH_TEXT = re.compile(r"^[0-9]+$")
MINIMUM_DEPTH = 1


class UsageError(Exception):
    pass


def parse_arguments(argv):
    if not argv or argv[0] not in OPTIONS:
        raise UsageError()
    command = argv[0]
    allowed = OPTIONS[command]
    values = {}
    positionals = []
    index = 1
    while index < len(argv):
        argument = argv[index]
        if argument.startswith("--"):
            if argument not in allowed:
                raise UsageError()
            if argument in VALUE_OPTIONS:
                index += 1
                if index >= len(argv):
                    raise UsageError()
                values[argument] = argv[index]
            else:
                values[argument] = True
        else:
            positionals.append(argument)
        index += 1
    if not positionals:
        raise UsageError()
    return command, positionals[0], positionals[1:], values


def parse_date_option(values, name):
    if name not in values:
        return None
    if not DATE_TEXT.match(values[name]):
        raise UsageError()
    try:
        return datetime.date.fromisoformat(values[name])
    except ValueError:
        raise UsageError()


def parse_depth(values):
    if "--depth" not in values:
        return None
    text = values["--depth"]
    if not DEPTH_TEXT.match(text) or int(text) < MINIMUM_DEPTH:
        raise UsageError()
    return int(text)


def main(argv, out, err):
    try:
        command, path, terms, values = parse_arguments(argv)
        start = parse_date_option(values, "--from")
        end = parse_date_option(values, "--to")
        depth = parse_depth(values)
    except UsageError:
        err.write(USAGE)
        return EXIT_USAGE
    try:
        with open(path, encoding="utf-8", newline="") as handle:
            text = handle.read()
    except OSError:
        err.write(f"ledger: cannot read {path}\n")
        return EXIT_USAGE
    journal = parse_journal(text)
    if command == "check":
        for line, message in journal.errors:
            out.write(f"{path}:{line}: {message}\n")
        if journal.errors:
            return EXIT_BAD_JOURNAL
        out.write(f"ok: {len(journal.transactions)} transactions, {journal.posting_count} postings\n")
        return EXIT_OK
    if journal.errors:
        line, message = journal.errors[0]
        err.write(f"{path}:{line}: {message}\n")
        return EXIT_BAD_JOURNAL
    if command == "balance":
        lines = balance_report(journal, start, end, terms, depth, "--zero" in values)
    elif command == "register":
        lines = register_report(journal, start, end, terms)
    elif command == "monthly":
        lines = monthly_report(journal, start, end, terms)
    else:
        lines = accounts_report(journal, depth)
    for line in lines:
        out.write(line + "\n")
    return EXIT_OK

