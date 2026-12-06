from decimal import Decimal

from ledger.amounts import format_number

ACCOUNT_SEPARATOR = ":"
COLUMN_GAP = "  "
RULE_CHARACTER = "-"
NOTHING = "0"
MONTH_LENGTH = 7


def selected_postings(journal, start, end, terms):
    lowered = [term.lower() for term in terms]
    ordered = sorted(journal.transactions, key=lambda transaction: transaction.date)
    for transaction in ordered:
        if start is not None and transaction.date < start:
            continue
        if end is not None and transaction.date > end:
            continue
        for posting in transaction.postings:
            if lowered and not any(term in posting.account.lower() for term in lowered):
                continue
            for value, commodity, _ in posting.amounts:
                yield transaction, posting.account, value, commodity


def amount_text(journal, value, commodity):
    return f"{format_number(value, journal.precision[commodity])} {commodity}"


def accounts_report(journal, depth):
    names = set()
    for transaction in journal.transactions:
        for posting in transaction.postings:
            if posting.amounts:
                names.add(truncate(posting.account, depth))
    return sorted(names)


def truncate(account, depth):
    if depth is None:
        return account
    return ACCOUNT_SEPARATOR.join(account.split(ACCOUNT_SEPARATOR)[:depth])


def balance_report(journal, start, end, terms, depth, show_zero):
    sums = {}
    for _, account, value, commodity in selected_postings(journal, start, end, terms):
        key = (truncate(account, depth), commodity)
        sums[key] = sums.get(key, Decimal(0)) + value
    rows = [(key, total) for key, total in sorted(sums.items()) if show_zero or total != 0]
    if not rows:
        return []
    totals = {}
    for (_, commodity), total in rows:
        totals[commodity] = totals.get(commodity, Decimal(0)) + total
    lines = [(amount_text(journal, total, commodity), account) for (account, commodity), total in rows]
    total_lines = [amount_text(journal, total, commodity) for commodity, total in sorted(totals.items()) if total != 0]
    if not total_lines:
        total_lines = [NOTHING]
    width = max(len(text) for text, _ in lines + [(text, None) for text in total_lines])
    out = [f"{text.rjust(width)}{COLUMN_GAP}{account}" for text, account in lines]
    out.append(RULE_CHARACTER * width)
    out.extend(text.rjust(width) for text in total_lines)
    return out


def register_report(journal, start, end, terms):
    running = {}
    out = []
    for transaction, account, value, commodity in selected_postings(journal, start, end, terms):
        running[commodity] = running.get(commodity, Decimal(0)) + value
        out.append(
            "\t".join(
                [
                    transaction.date.isoformat(),
                    transaction.description,
                    account,
                    amount_text(journal, value, commodity),
                    amount_text(journal, running[commodity], commodity),
                ]
            )
        )
    return out


def monthly_report(journal, start, end, terms):
    sums = {}
    for transaction, _, value, commodity in selected_postings(journal, start, end, terms):
        key = (transaction.date.isoformat()[:MONTH_LENGTH], commodity)
        sums[key] = sums.get(key, Decimal(0)) + value
    return [f"{month}\t{amount_text(journal, total, commodity)}" for (month, commodity), total in sorted(sums.items())]
