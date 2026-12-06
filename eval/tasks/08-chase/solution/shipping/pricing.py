PERCENT = 100
HALF = PERCENT // 2
TIERS = ((50, 20), (10, 10))


def discount_percent(qty):
    for threshold, percent in TIERS:
        if qty >= threshold:
            return percent
    return 0


def line_revenue(qty, unit_cents):
    gross = qty * unit_cents
    discount = (gross * discount_percent(qty) + HALF) // PERCENT
    return gross - discount
