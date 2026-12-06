const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { run } = require("../src/cli");

function capture() {
  let text = "";
  return { write: (chunk) => (text += chunk), text: () => text };
}

test("the example order prints the invoice described in the task", () => {
  const out = capture();
  const err = capture();
  const code = run([path.join(__dirname, "..", "examples", "order.json")], out, err);
  assert.equal(err.text(), "");
  assert.equal(code, 0);
  assert.equal(
    out.text(),
    [
      "Invoice for Jane Doe",
      "3 x MUG-01 @ 8.50 = 25.50",
      "2 x TEA-12 @ 4.20 = 8.40",
      "Subtotal: 33.90",
      "Discount: -3.39",
      "Tax (8.25%): 2.51",
      "Shipping: 5.99",
      "Total: 39.01",
      "",
    ].join("\n"),
  );
});
