import datetime
from dataclasses import dataclass


@dataclass(frozen=True)
class Line:
    order_id: str
    placed: datetime.date
    customer: str
    sku: str
    qty: int
    unit_cents: int
