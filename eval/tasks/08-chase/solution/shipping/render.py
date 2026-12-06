HEADER = "month\torders\tunits\trevenue"
CENTS_PER_UNIT = 100


def money(cents):
    return f"{cents // CENTS_PER_UNIT}.{cents % CENTS_PER_UNIT:02d}"


def bucket_row(name, bucket):
    return f"{name}\t{len(bucket.orders)}\t{bucket.units}\t{money(bucket.revenue)}"


def render_report(summary, skipped):
    months, total = summary
    rows = [HEADER]
    rows.extend(bucket_row(month, bucket) for month, bucket in months)
    rows.append(bucket_row("total", total))
    rows.append(f"skipped\t{skipped}")
    return "\n".join(rows) + "\n"
