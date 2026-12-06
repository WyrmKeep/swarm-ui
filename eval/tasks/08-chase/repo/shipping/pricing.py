PERCENT = 100
TIERS = ((50, 20), (10, 10))


def discount_percent(qty):
    for threshold, percent in TIERS:
        if qty > threshold:
            return percent
    return 0


def line_revenue(qty, unit_cents):
    gross = qty * unit_cents
    discount = round(gross * discount_percent(qty) / PERCENT)
    return gross - discount
