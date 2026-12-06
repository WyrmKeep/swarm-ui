# Fix six reported bugs in shopkit

`shopkit` is a small Python package (standard library only) with helpers for a web shop. Six bugs have been reported. Fix them in the package without changing any function name or signature. Existing correct behaviour must stay as it is.

## 1. Pagination (`shopkit.paginate`)

Page 1 of a product list starts at the second item, and the last page of a list that does not divide evenly is never shown.

Expected: pages are numbered from 1. `page(items, number, size)` returns the items on that page as a list, so `page(list(range(10)), 1, 4)` is `[0, 1, 2, 3]` and `page(list(range(10)), 3, 4)` is `[8, 9]`. `page_count(total, size)` is the number of pages needed for `total` items: `page_count(10, 4)` is `3`, `page_count(8, 4)` is `2`, `page_count(0, 4)` is `0`. A page number below 1 or above the page count gives `[]`. A `size` below 1 raises `ValueError` in both functions.

## 2. Prices (`shopkit.money`)

Splitting a bill loses cents, large prices have no thousands separators, and negative prices print the minus sign in the wrong place.

Expected: `format_price(cents)` takes an integer number of cents. `format_price(1999)` is `"$19.99"`, `format_price(5)` is `"$0.05"`, `format_price(0)` is `"$0.00"`, `format_price(123456789)` is `"$1,234,567.89"`, `format_price(-5)` is `"-$0.05"`, `format_price(-123456)` is `"-$1,234.56"`. It must be exact for every integer, however large. `split_evenly(cents, parts)` returns a list of `parts` integers that add up to `cents`: the first `cents % parts` entries are one cent larger than the rest, so `split_evenly(100, 3)` is `[34, 33, 33]`. A negative amount is split as its absolute value and then each entry is negated: `split_evenly(-100, 3)` is `[-34, -33, -33]`. `parts` below 1 raises `ValueError`.

## 3. Dates (`shopkit.dates`)

A subscription that renews on the 31st crashes in shorter months, adding months in November or December gives a wrong date or crashes, and ages are one year too high before the birthday.

Expected: `add_months(day, months)` takes a `datetime.date` and a whole number of months (positive, zero or negative) and returns a `date` that many months later with the same day of the month, or the last day of that month if it has no such day: `add_months(date(2024, 1, 31), 1)` is `date(2024, 2, 29)`, `add_months(date(2023, 11, 15), 2)` is `date(2024, 1, 15)`, `add_months(date(2024, 12, 31), 1)` is `date(2025, 1, 31)`, `add_months(date(2024, 3, 31), -1)` is `date(2024, 2, 29)`, `add_months(date(2024, 1, 15), -1)` is `date(2023, 12, 15)`, `add_months(date(2024, 5, 20), 12)` is `date(2025, 5, 20)`. `age_in_years(born, today)` is the number of completed years: born 2000-06-15, on 2024-06-14 it is `23`, on 2024-06-15 it is `24`.

## 4. Cart (`shopkit.cart`)

Items added to one customer's cart show up in the next customer's new cart.

Expected: every `Cart()` starts empty and carts never share items. `Cart(items)` starts with the items of the given list, but works on its own copy: adding to the cart does not change the list that was passed in, and changing that list later does not change the cart. `cart.items` stays a list of `{"sku", "price", "quantity"}` dictionaries.

## 5. Product search (`shopkit.search`)

Searching for `c++` raises an error, searching for `a.c` also finds `abc`, and `Mouse` does not find `wireless mouse`.

Expected: `search(products, query)` returns the products, in their original order, whose `"name"` contains `query` as plain text, ignoring upper and lower case. An empty `query` returns all products. The result is a new list.

## 6. Email check (`shopkit.validate`)

Addresses followed by other text, or by a newline, are accepted, and so are addresses with accented letters.

Expected: `is_valid_email(text)` is true only if the whole text is: a local part of one or more ASCII letters, digits and the characters `.`, `_`, `+`, `-`; then `@`; then a domain of two or more labels separated by `.`, each label one or more ASCII letters, digits or `-`. Nothing before or after, no whitespace, no newline. `a@b.co` and `a_b+c@d.e.f` are valid; `a@b`, `a b@c.co`, `a@b.co\n`, `a@b.co extra`, `@b.co`, `a@.co`, `a@b..co` and `é@b.co` are not.
