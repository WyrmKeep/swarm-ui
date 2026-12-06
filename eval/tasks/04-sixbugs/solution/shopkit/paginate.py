MIN_SIZE = 1


def check_size(size):
    if size < MIN_SIZE:
        raise ValueError("size must be at least 1")


def page_count(total, size):
    check_size(size)
    return -(-total // size)


def page(items, number, size):
    check_size(size)
    if number < 1 or number > page_count(len(items), size):
        return []
    start = (number - 1) * size
    return list(items[start:start + size])
