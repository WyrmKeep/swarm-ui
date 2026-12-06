const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { invoice } = require("./helpers");

const cases = JSON.parse(fs.readFileSync(path.join(__dirname, "cases.json"), "utf8"));

for (const [index, entry] of cases.entries()) {
  test(`generated order ${index}: ${JSON.stringify(entry.order).slice(0, 80)}`, () => {
    const asText = invoice(entry.order);
    assert.equal(asText.err, "");
    assert.equal(asText.code, 0);
    assert.equal(asText.out, entry.text);
    const asJson = invoice(entry.order, "--json");
    assert.equal(asJson.err, "");
    assert.equal(asJson.code, 0);
    assert.equal(asJson.out, JSON.stringify(entry.json) + "\n");
  });
}
