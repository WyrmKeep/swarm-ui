const test = require("node:test");
const assert = require("node:assert/strict");
const { kit } = require("./helpers");

test("tac reverses lines", () => {
  assert.equal(kit(["tac"], "1\n2\n3\n").out, "3\n2\n1\n");
  assert.equal(kit(["tac"], "1\n2\n3").out, "3\n2\n1\n");
  assert.equal(kit(["tac"], "").out, "");
  assert.equal(kit(["tac"], "a\n\nb\n").out, "b\n\na\n");
});
