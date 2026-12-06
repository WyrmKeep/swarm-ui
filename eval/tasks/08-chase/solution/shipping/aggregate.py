from dataclasses import dataclass, field

from shipping.pricing import line_revenue

MONTH_LENGTH = 7


@dataclass
class Bucket:
    orders: set = field(default_factory=set)
    units: int = 0
    revenue: int = 0

    def add(self, line):
        self.orders.add(line.order_id)
        self.units += line.qty
        self.revenue += line_revenue(line.qty, line.unit_cents)


def summarise(lines):
    months = {}
    total = Bucket()
    for line in lines:
        month = line.placed.isoformat()[:MONTH_LENGTH]
        months.setdefault(month, Bucket()).add(line)
        total.add(line)
    return sorted(months.items()), total
