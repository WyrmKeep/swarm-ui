const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { execute, invoice, order, withFile } = require("./helpers");

function fails(content, message, ...flags) {
  const result = invoice(content, ...flags);
  assert.equal(result.out, "");
  assert.equal(result.code, 1);
  assert.equal(result.err, `invoice: ${message}\n`);
}

const GOOD = { customer: "T", items: [{ sku: "A", qty: 1, price: 1 }] };

test("the command line", () => {
  for (const argv of [[], ["a", "b"], ["--bogus"], ["--json"], ["--json", "--json"], ["--json", "a", "b"], ["-x", "a"]]) {
    const result = execute(argv);
    assert.equal(result.out, "", JSON.stringify(argv));
    assert.equal(result.code, 2, JSON.stringify(argv));
    assert.equal(result.err, "usage: invoice ORDER.json [--json]\n", JSON.stringify(argv));
  }
});

test("a file that cannot be read", () => {
  const missing = path.join(__dirname, "no-such-order.json");
  const result = execute([missing]);
  assert.equal(result.out, "");
  assert.equal(result.code, 2);
  assert.equal(result.err, `invoice: cannot read ${missing}\n`);
  assert.equal(execute([__dirname, "--json"]).code, 2);
});

test("a file that is not JSON", () => {
  withFile("{not json", (file) => {
    const result = execute([file]);
    assert.equal(result.out, "");
    assert.equal(result.code, 1);
    assert.equal(result.err, `invoice: ${file} is not valid JSON\n`);
  });
  withFile("", (file) => assert.equal(execute([file]).code, 1));
});

test("the order is not an object", () => {
  for (const content of ["[]", "null", "5", '"x"', "true"]) fails(content, "order must be an object");
});

test("the customer", () => {
  fails({ items: GOOD.items }, "customer is required");
  fails({ customer: "", items: GOOD.items }, "customer is required");
  fails({ customer: "   ", items: GOOD.items }, "customer is required");
  fails({ customer: 5, items: GOOD.items }, "customer is required");
  fails({ customer: null, items: GOOD.items }, "customer is required");
});

test("the items", () => {
  fails({ customer: "T" }, "order has no items");
  fails({ customer: "T", items: [] }, "order has no items");
  fails({ customer: "T", items: {} }, "order has no items");
  fails({ customer: "T", items: "x" }, "order has no items");
});

test("an item without a sku", () => {
  fails({ customer: "T", items: [{ qty: 1, price: 1 }] }, "item 1: sku is required");
  fails({ customer: "T", items: [{ sku: "", qty: 1, price: 1 }] }, "item 1: sku is required");
  fails({ customer: "T", items: [{ sku: 3, qty: 1, price: 1 }] }, "item 1: sku is required");
  fails({ customer: "T", items: [null] }, "item 1: sku is required");
  fails({ customer: "T", items: [{ sku: "A", qty: 1, price: 1 }, 5] }, "item 2: sku is required");
});

test("a bad quantity", () => {
  for (const qty of [0, -1, 1.5, "2", null, undefined, 1e400]) {
    const item = { sku: "A", price: 1 };
    if (qty !== undefined) item.qty = qty;
    fails({ customer: "T", items: [item] }, "item 1: qty must be a whole number of at least 1");
  }
});

test("a bad price", () => {
  for (const price of [-1, -0.01, 1.005, 0.001, "5", null, 2.345]) {
    fails({ customer: "T", items: [{ sku: "A", qty: 1, price }] }, "item 1: price must be a number of at least 0 with at most two decimals");
  }
  fails('{"customer":"T","items":[{"sku":"A","qty":1}]}', "item 1: price must be a number of at least 0 with at most two decimals");
});

test("prices that look long but are fine", () => {
  for (const price of [19.99, 0.07, 1.15, 100, 0, 4.35, 1e2, 12.1]) {
    const result = invoice({ customer: "T", items: [{ sku: "A", qty: 1, price }] });
    assert.equal(result.code, 0, String(price));
  }
});

test("the problems are reported in the documented order, one at a time", () => {
  fails({ customer: "", items: [] }, "customer is required");
  fails({ customer: "T", items: [{ sku: "", qty: 0, price: -1 }] }, "item 1: sku is required");
  fails({ customer: "T", items: [{ sku: "A", qty: 0, price: -1 }] }, "item 1: qty must be a whole number of at least 1");
  fails({ customer: "T", items: [{ sku: "A", qty: 1, price: 1 }, { sku: "B", qty: 1, price: -1 }, { qty: 1, price: 1 }] }, "item 2: price must be a number of at least 0 with at most two decimals");
  fails({ customer: "T", items: [{ sku: "A", qty: 1, price: 1 }, { sku: "B", qty: 1, price: 1 }, { sku: "", qty: 1, price: 1 }], taxRate: -1 }, "item 3: sku is required");
  fails({ customer: "T", items: [{ sku: "A", qty: 1, price: 1 }], taxRate: -1, coupon: "NOPE" }, "taxRate must be a number from 0 to 100 with at most two decimals");
});

test("the tax rate", () => {
  for (const taxRate of [-1, 100.01, 101, "8", null, 8.255, 0.001, true]) {
    fails({ ...GOOD, taxRate }, "taxRate must be a number from 0 to 100 with at most two decimals");
  }
  for (const taxRate of [0, 100, 8.25, 0.01, 99.99, 5]) {
    assert.equal(invoice({ ...GOOD, taxRate }).code, 0, String(taxRate));
  }
});

test("the coupon", () => {
  fails({ ...GOOD, coupon: "NOPE" }, "unknown coupon: NOPE");
  fails({ ...GOOD, coupon: "save10" }, "unknown coupon: save10");
  fails({ ...GOOD, coupon: "SAVE10 " }, "unknown coupon: SAVE10 ");
  fails({ ...GOOD, coupon: "" }, "unknown coupon: ");
  for (const coupon of ["SAVE10", "SAVE25", "FREESHIP", "FIVEOFF"]) {
    assert.equal(invoice({ ...GOOD, coupon }).code, 0, coupon);
  }
});

test("errors do not depend on --json", () => {
  fails({ customer: "T", items: [] }, "order has no items", "--json");
});

test("an order with unknown extra keys is fine", () => {
  const result = invoice({ ...order([[1, 10]]), note: "hello", items: [{ sku: "A", qty: 1, price: 10, colour: "red" }] });
  assert.equal(result.code, 0);
});
