# invoice: move the invoice tool from floating-point dollars to exact cents

`invoice` is a small Node 20 command line tool with no dependencies: `node bin/invoice.js ORDER.json [--json]` prints an invoice for an order. The current code in `src/invoice.js` adds up floating-point dollars, and its totals, tax and output format are wrong in the ways listed below. Change it, step by step, so that the tool behaves as described here. `src/cli.js` must keep exporting `run(argv, stdout, stderr)`, which returns the exit code and writes to the two streams through `write(text)` only (`bin/invoice.js` calls it); the other modules are yours to arrange. `node --test test/` runs one example, `examples/order.json`.

The steps build on each other: the amounts of step 1 feed the tax of step 2, the discounts of step 3 change what is taxed, and the checks and JSON of step 4 describe the result.

## The order file

```json
{
  "customer": "Jane Doe",
  "items": [
    { "sku": "MUG-01", "qty": 3, "price": 8.5 },
    { "sku": "TEA-12", "qty": 2, "price": 4.2 }
  ],
  "taxRate": 8.25,
  "coupon": "SAVE10"
}
```

`customer` is a non-empty string. `items` is a non-empty array; each item has a non-empty string `sku`, a whole number `qty` of at least 1 and a `price` in dollars (a number of at least 0 with at most two decimals). `taxRate` is optional (a percentage from 0 to 100 with at most two decimals, default 0). `coupon` is optional. Orders stay far below 1,000,000 dollars, so no number gets larger than JavaScript can add exactly.

## Step 1: exact money

All money is whole cents, stored as integers. A price of `19.99` is `1999` cents (`19.99 * 100` is not exactly 1999 in floating point; round it to the nearest whole number). A line's `net` is `qty * unitCents`. Never add dollars as floating-point numbers. Money is printed as dollars and cents with two digits of cents and no thousands separator (`5.00`, `0.07`, `1234.50`);

## Step 2: tax per line

Tax is worked out for each line, not for the whole order: `lineTax = round(lineTaxable * taxRate / 100)`, in whole cents, with halves rounded up, using exact integer arithmetic on the rate in hundredths of a percent (8.25% is 825). The order's tax is the sum of the line taxes. `lineTaxable` is the line's net after its discount (step 3).

## Step 3: coupons and shipping

The coupon codes are `SAVE10`, `SAVE25`, `FREESHIP` and `FIVEOFF`, written exactly so (anything else is an error, step 4).

- `SAVE10` and `SAVE25` take 10% and 25% off every line: `lineDiscount = round(net * percent / 100)`, halves rounded up, whole cents.
- `FREESHIP` makes shipping free.
- `FIVEOFF` deducts a voucher of 5.00 (500 cents) from the end of the calculation, after tax and shipping.
- Shipping is 5.99 unless the order's discounted subtotal (the sum of the nets minus the sum of the line discounts) is 50.00 or more, or the coupon is `FREESHIP`; then it is 0.00.
- Total = discounted subtotal + tax + shipping - voucher.

## Output

Without `--json`, the output is these lines, each ending with `\n`:

```
Invoice for Jane Doe
3 x MUG-01 @ 8.50 = 25.50
2 x TEA-12 @ 4.20 = 8.40
Subtotal: 33.90
Discount: -3.39
Tax (8.25%): 2.51
Shipping: 5.99
Total: 39.01
```

One line `QTY x SKU @ UNIT = NET` per item in the order of the file (`UNIT` is the unit price, `NET` the line net before any discount); `Subtotal:` is the sum of the nets before any discount; `Discount:` with a `-` before the amount is the sum of the line discounts, and is left out when it is 0; `Tax (RATE%):` where `RATE` is `taxRate` written as JavaScript writes the number (`8.25`, `8.5`, `8`; `0` when there is none), always printed; `Shipping:` always printed; `Voucher:` with a `-` before the amount is printed after `Shipping:` and left out when it is 0; `Total:` last.

With `--json` the output is one line, `JSON.stringify` of an object with these keys in this order, then `\n`: `customer`, `lines` (an array with, for each item and in this key order, `sku`, `qty`, `unitCents`, `netCents`, `discountCents`, `taxCents`), `subtotalCents` (before discounts), `discountCents`, `taxCents`, `shippingCents`, `voucherCents` and `totalCents`. All amounts are integers.

For the example above, the JSON output is:

```
{"customer":"Jane Doe","lines":[{"sku":"MUG-01","qty":3,"unitCents":850,"netCents":2550,"discountCents":255,"taxCents":189},{"sku":"TEA-12","qty":2,"unitCents":420,"netCents":840,"discountCents":84,"taxCents":62}],"subtotalCents":3390,"discountCents":339,"taxCents":251,"shippingCents":599,"voucherCents":0,"totalCents":3901}
```

## Step 4: checks and errors

`--json` may stand before or after the file name. No file, two files, or an option other than `--json` prints `usage: invoice ORDER.json [--json]` to standard error and exits with 2. A file that cannot be read prints `invoice: cannot read FILE` to standard error and exits with 2. A file that is not JSON prints `invoice: FILE is not valid JSON` and exits with 1. An order that breaks the rules prints `invoice: MESSAGE` on standard error, writes nothing to standard output and exits with 1; only the first problem is reported, checking in this order, with `N` the position of the item counted from 1:

1. the order is not a JSON object: `order must be an object`
2. `customer` is not a non-empty string: `customer is required` (a string of only spaces counts as empty)
3. `items` is missing, not an array or empty: `order has no items`
4. for each item in turn (an item that is not an object has no `sku`): `item N: sku is required`, then `item N: qty must be a whole number of at least 1`, then `item N: price must be a number of at least 0 with at most two decimals`
5. `taxRate` is present and wrong: `taxRate must be a number from 0 to 100 with at most two decimals`
6. `coupon` is present and not one of the four codes: `unknown coupon: CODE` (CODE as written)

On success the exit code is 0 and nothing is written to standard error.
