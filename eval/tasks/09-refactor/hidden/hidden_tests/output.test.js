const test = require("node:test");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { ROOT, invoice, order, withFile } = require("./helpers");

test("the text of an invoice with every line", () => {
  const result = invoice(order([[3, 8.5], [2, 4.2]], { customer: "Jane Doe", taxRate: 8.25, coupon: "SAVE10" }));
  assert.equal(
    result.out,
    ["Invoice for Jane Doe", "3 x S1 @ 8.50 = 25.50", "2 x S2 @ 4.20 = 8.40", "Subtotal: 33.90", "Discount: -3.39", "Tax (8.25%): 2.51", "Shipping: 5.99", "Total: 39.01", ""].join("\n"),
  );
});

test("lines for a discount and a voucher are left out when there is none", () => {
  const plain = invoice(order([[1, 10]]));
  assert.equal(plain.out, ["Invoice for Test", "1 x S1 @ 10.00 = 10.00", "Subtotal: 10.00", "Tax (0%): 0.00", "Shipping: 5.99", "Total: 15.99", ""].join("\n"));
  const voucher = invoice(order([[1, 10]], { coupon: "FIVEOFF" }));
  assert.equal(voucher.out, ["Invoice for Test", "1 x S1 @ 10.00 = 10.00", "Subtotal: 10.00", "Tax (0%): 0.00", "Shipping: 5.99", "Voucher: -5.00", "Total: 10.99", ""].join("\n"));
  const both = invoice(order([[1, 10]], { coupon: "SAVE25" }));
  assert.equal(both.out, ["Invoice for Test", "1 x S1 @ 10.00 = 10.00", "Subtotal: 10.00", "Discount: -2.50", "Tax (0%): 0.00", "Shipping: 5.99", "Total: 13.49", ""].join("\n"));
});

test("a free shipping line says 0.00", () => {
  const result = invoice(order([[1, 60]], { coupon: "FREESHIP" }));
  assert.match(result.out, /\nShipping: 0\.00\n/);
});

test("the tax rate is written as JavaScript writes the number", () => {
  for (const [rate, text] of [[8.5, "8.5"], [8, "8"], [0, "0"], [7.25, "7.25"], [100, "100"], [0.5, "0.5"]]) {
    const result = invoice(order([[1, 10]], { taxRate: rate }));
    assert.match(result.out, new RegExp(`\\nTax \\(${text.replace(".", "\\.")}%\\): `), text);
  }
  assert.match(withFile('{"customer":"T","items":[{"sku":"A","qty":1,"price":10}],"taxRate":8.50}', (file) => require("./helpers").execute([file]).out), /\nTax \(8\.5%\): 0\.85\n/);
});

test("money has two digits of cents and no separators", () => {
  const result = invoice(order([[1, 1234567.89], [1, 0.07], [1, 5]]));
  assert.match(result.out, /\n1 x S1 @ 1234567\.89 = 1234567\.89\n1 x S2 @ 0\.07 = 0\.07\n1 x S3 @ 5\.00 = 5\.00\n/);
  assert.match(result.out, /\nSubtotal: 1234572\.96\n/);
});

test("the customer name is used as it is", () => {
  const result = invoice(order([[1, 10]], { customer: "Zoë  <b>&</b> \"Q\"" }));
  assert.equal(result.out.split("\n")[0], "Invoice for Zoë  <b>&</b> \"Q\"");
});

test("the json output is one line with the keys in order", () => {
  const result = invoice(order([[2, 5]], { taxRate: 10, coupon: "SAVE10" }), "--json");
  assert.equal(
    result.out,
    '{"customer":"Test","lines":[{"sku":"S1","qty":2,"unitCents":500,"netCents":1000,"discountCents":100,"taxCents":90}],"subtotalCents":1000,"discountCents":100,"taxCents":90,"shippingCents":599,"voucherCents":0,"totalCents":1589}\n',
  );
});

test("--json may stand first", () => {
  withFile(order([[2, 5]]), (file) => {
    const before = require("./helpers").execute(["--json", file]);
    const after = require("./helpers").execute([file, "--json"]);
    assert.equal(before.code, 0);
    assert.equal(before.out, after.out);
    assert.ok(before.out.startsWith('{"customer":"Test"'));
  });
});

test("success writes nothing to standard error", () => {
  assert.equal(invoice(order([[1, 10]])).err, "");
  assert.equal(invoice(order([[1, 10]]), "--json").err, "");
});

test("bin/invoice.js runs the same code", () => {
  withFile(order([[2, 5]], { taxRate: 10 }), (file) => {
    const completed = spawnSync(process.execPath, [path.join(ROOT, "bin", "invoice.js"), file], { encoding: "utf8" });
    assert.equal(completed.status, 0);
    assert.equal(completed.stderr, "");
    assert.equal(completed.stdout, ["Invoice for Test", "2 x S1 @ 5.00 = 10.00", "Subtotal: 10.00", "Tax (10%): 1.00", "Shipping: 5.99", "Total: 16.99", ""].join("\n"));
    const failed = spawnSync(process.execPath, [path.join(ROOT, "bin", "invoice.js")], { encoding: "utf8" });
    assert.equal(failed.status, 2);
    assert.match(failed.stderr, /^usage: /);
  });
});
