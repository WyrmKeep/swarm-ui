const test = require("node:test");
const assert = require("node:assert/strict");
const { kit } = require("./helpers");

test("nl numbers lines with width 6 and a tab", () => {
  assert.equal(kit(["nl"], "a\nb\n").out, "     1\ta\n     2\tb\n");
});

test("nl does not number empty lines", () => {
  assert.equal(kit(["nl"], "a\n\nb\n").out, "     1\ta\n\n     2\tb\n");
});

test("nl -w and -s", () => {
  assert.equal(kit(["nl", "-w", "3", "-s", ": "], "x\ny\n").out, "  1: x\n  2: y\n");
  assert.equal(kit(["nl", "-s", ""], "x\n").out, "     1x\n");
  assert.equal(kit(["nl", "-w", "1"], "x\n".repeat(10)).out, Array.from({ length: 10 }, (_, i) => `${i + 1}\tx\n`).join(""));
});

test("nl rejects a bad width", () => {
  for (const bad of ["0", "x", "-2", "1.5"]) {
    const result = kit(["nl", "-w", bad], "a\n");
    assert.equal(result.code, 1, bad);
    assert.equal(result.err, `nl: invalid width: ${bad}\n`);
  }
});
