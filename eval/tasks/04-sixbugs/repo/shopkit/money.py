def format_price(cents):
    return "$%.2f" % (cents / 100)


def split_evenly(cents, parts):
    share = cents // parts
    return [share] * parts
