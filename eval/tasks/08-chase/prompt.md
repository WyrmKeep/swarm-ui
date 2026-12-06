# shipping: the order report is broken

`shipping` is a small Python package (standard library only, Python 3.10 or later) that reads an export of order lines and prints a monthly report. It is run as `python -m shipping FILE`. The sample export `data/orders.csv` should produce exactly the text in `data/expected.tsv`, but it does not: the command fails. Make the program behave as described below, so that the sample passes and so does any other export. `python -m unittest discover -s tests` runs the sample as a test. Do not change the command line, the module and function names in `shipping/`, `data/` or `tests/`; fix the code.

## What the program does

**Input.** A CSV file (UTF-8, with or without a byte order mark, lines ending in `\n` or `\r\n`, quoted fields allowed as in the `csv` module) whose first row names the columns. It must have the columns `order_id`, `placed`, `customer`, `sku`, `qty` and `unit_cents` (exact spelling; other columns are ignored and the order of the columns does not matter). If one is missing, the program writes `shipping: missing column NAME` to standard error and exits with 1, `NAME` being the first missing one in the order just given (an empty file misses `order_id`). Every other row is one order line. A row with no characters at all is ignored; every other row that is not valid is skipped and counted.

**A valid line.**
- The fields are trimmed of spaces and tabs at both ends before anything else.
- `order_id`, `customer` and `sku` are not empty.
- `placed` is a date `YYYY-MM-DD` that exists, optionally followed by `T` and a time `HH:MM:SS` (`00` to `23`, `00` to `59`, `00` to `59`); anything else is invalid (`2024-02-30`, `2024-01-05 10:00:00`, `2024-01-05T10:00`, `2024-01-05T10:00:00Z` are invalid).
- `qty` is one or more digits and at least 1; `unit_cents` is one or more digits (0 is allowed).
- A row too short to have a value for one of those six columns is not valid. Fields after the last column of the header are ignored.

**Revenue of a line** is whole cents, calculated exactly with integers (never with floating point numbers): `gross = qty * unit_cents`; the discount is 20% for `qty` of 50 or more, 10% for `qty` of 10 or more up to 49, and none below 10; the discount in cents is `gross * percent / 100` rounded to the nearest cent, halves rounded up; revenue is `gross - discount`. For example `qty 11` at `15` cents has gross 165, a discount of 16.5 which is 17, and revenue 148.

**Report.** Lines are grouped by the month of their `placed` date (`YYYY-MM`; the time is ignored). For each month and for the whole file:
- `orders`: the number of different `order_id` values among the valid lines of that month (for the whole file: among all valid lines, so an order with lines in two months counts once in the total and once in each month). Order ids are compared after trimming, case-sensitive.
- `units`: the sum of `qty`.
- `revenue`: the sum of the revenue of the lines, written as dollars and cents: `12.05`, `0.07`, `1234.50` (two digits of cents, no thousands separator).

Standard output is, each line ending with `\n` and its fields separated by tab characters: the header `month`, `orders`, `units`, `revenue`; one line per month that has a valid line, oldest month first; a line starting with `total`; and a line `skipped` followed by the number of skipped rows. With no valid line there is no month line and the total line is `total`, `0`, `0`, `0.00`. The exit code is 0.

Other errors: no argument, or more than one, prints a line starting with `usage:` to standard error and exits with 2; a file that cannot be opened prints `shipping: cannot read FILE` to standard error and exits with 2. In both cases nothing is written to standard output.

## Sample

```
$ python -m shipping data/orders.csv
shipping: missing column order_id
```

The expected output for this file is in `data/expected.tsv`.
