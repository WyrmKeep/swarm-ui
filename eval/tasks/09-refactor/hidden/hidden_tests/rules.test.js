const test = require("node:test");
const assert = require("node:assert/strict");
const { asJson, order } = require("./helpers");

test("prices become exact cents", () => {
  const result = asJson(order([[1, 1.15], [1, 0.1], [3, 19.99], [100, 0.07], [1, 0], [1, 4.35], [1, 8.2], [1, 0.29]]));
  assert.deepEqual(result.lines.map((line) => line.unitCents), [115, 10, 1999, 7, 0, 435, 820, 29]);
  assert.deepEqual(result.lines.map((line) => line.netCents), [115, 10, 5997, 700, 0, 435, 820, 29]);
});

test("ten times 0.1 is exactly one dollar", () => {
  const result = asJson(order(Array.from({ length: 10 }, () => [1, 0.1])));
  assert.equal(result.subtotalCents, 100);
  assert.equal(result.totalCents, 100 + 599);
});

test("large amounts stay exact", () => {
  const result = asJson(order([[10, 99999.99], [7, 12345.67]]));
  assert.equal(result.subtotalCents, 99999990 + 8641969);
  assert.equal(result.totalCents, 99999990 + 8641969);
  assert.equal(result.shippingCents, 0);
});

test("tax is worked out for every line and the halves go up", () => {
  const result = asJson(order([[1, 0.05], [1, 0.05]], { taxRate: 10 }));
  assert.deepEqual(result.lines.map((line) => line.taxCents), [1, 1]);
  assert.equal(result.taxCents, 2);
  assert.equal(result.totalCents, 10 + 2 + 599);
});

test("tax at a rate with hundredths of a percent", () => {
  const result = asJson(order([[1, 22.95], [1, 7.56], [1, 14.35]], { taxRate: 8.25 }));
  assert.deepEqual(result.lines.map((line) => line.taxCents), [189, 62, 118]);
  assert.equal(result.taxCents, 369);
});

test("half a cent of tax goes up", () => {
  assert.equal(asJson(order([[1, 0.2]], { taxRate: 2.5 })).taxCents, 1);
  assert.equal(asJson(order([[1, 1]], { taxRate: 0.5 })).taxCents, 1);
  assert.equal(asJson(order([[1, 0.6]], { taxRate: 2.5 })).taxCents, 2);
  assert.equal(asJson(order([[1, 3.45]], { taxRate: 10 })).taxCents, 35);
  assert.equal(asJson(order([[1, 0.01]], { taxRate: 49.99 })).taxCents, 0);
  assert.equal(asJson(order([[1, 0.01]], { taxRate: 50 })).taxCents, 1);
});

test("a rate of 0, a missing rate and a rate of 100", () => {
  assert.equal(asJson(order([[1, 12.34]])).taxCents, 0);
  assert.equal(asJson(order([[1, 12.34]], { taxRate: 0 })).taxCents, 0);
  assert.equal(asJson(order([[1, 12.34]], { taxRate: 100 })).taxCents, 1234);
});

test("the percentage coupons discount each line and the halves go up", () => {
  const result = asJson(order([[1, 0.05], [1, 0.15], [1, 0.25]], { coupon: "SAVE10" }));
  assert.deepEqual(result.lines.map((line) => line.discountCents), [1, 2, 3]);
  assert.equal(result.discountCents, 6);
  const quarter = asJson(order([[1, 0.02], [1, 0.06], [1, 10]], { coupon: "SAVE25" }));
  assert.deepEqual(quarter.lines.map((line) => line.discountCents), [1, 2, 250]);
});

test("tax is taken on the discounted line", () => {
  const result = asJson(order([[3, 8.5], [2, 4.2]], { taxRate: 8.25, coupon: "SAVE10" }));
  assert.deepEqual(result.lines.map((line) => [line.discountCents, line.taxCents]), [[255, 189], [84, 62]]);
  assert.equal(result.totalCents, 3051 + 251 + 599);
});

test("other coupons do not discount lines", () => {
  for (const coupon of ["FREESHIP", "FIVEOFF"]) {
    const result = asJson(order([[2, 10]], { coupon }));
    assert.equal(result.discountCents, 0);
    assert.equal(result.lines[0].discountCents, 0);
  }
});

test("shipping is free from 50.00 on the discounted subtotal", () => {
  assert.equal(asJson(order([[1, 49.99]])).shippingCents, 599);
  assert.equal(asJson(order([[1, 50]])).shippingCents, 0);
  assert.equal(asJson(order([[1, 50.01]])).shippingCents, 0);
  assert.equal(asJson(order([[1, 55.55]], { coupon: "SAVE10" })).shippingCents, 599);
  assert.equal(asJson(order([[1, 55.56]], { coupon: "SAVE10" })).shippingCents, 0);
  assert.equal(asJson(order([[1, 66.66]], { coupon: "SAVE25" })).shippingCents, 599);
  assert.equal(asJson(order([[1, 66.67]], { coupon: "SAVE25" })).shippingCents, 0);
});

test("the shipping threshold does not look at the tax", () => {
  assert.equal(asJson(order([[1, 45]], { taxRate: 20 })).shippingCents, 599);
});

test("free shipping with a coupon", () => {
  const result = asJson(order([[1, 1]], { coupon: "FREESHIP" }));
  assert.equal(result.shippingCents, 0);
  assert.equal(result.totalCents, 100);
});

test("the voucher comes off after tax and shipping", () => {
  const result = asJson(order([[1, 10]], { taxRate: 10, coupon: "FIVEOFF" }));
  assert.equal(result.voucherCents, 500);
  assert.equal(result.taxCents, 100);
  assert.equal(result.totalCents, 1000 + 100 + 599 - 500);
  const rich = asJson(order([[1, 100]], { coupon: "FIVEOFF" }));
  assert.equal(rich.totalCents, 10000 - 500);
  assert.equal(rich.shippingCents, 0);
});

test("an order of free items still pays shipping", () => {
  const result = asJson(order([[3, 0]]));
  assert.equal(result.subtotalCents, 0);
  assert.equal(result.totalCents, 599);
});

test("without a coupon there is no voucher and no discount", () => {
  const result = asJson(order([[1, 10]]));
  assert.equal(result.discountCents, 0);
  assert.equal(result.voucherCents, 0);
});

test("a coupon is exact and case-sensitive", () => {
  const result = asJson(order([[1, 10]], { coupon: "SAVE10" }));
  assert.equal(result.discountCents, 100);
});
