const test = require("node:test");
const assert = require("node:assert/strict");
const { kit, file } = require("./helpers");

test("head defaults to ten lines", () => {
  const text = Array.from({ length: 15 }, (_, index) => `l${index + 1}`).join("\n") + "\n";
  assert.equal(kit(["head"], text).out, Array.from({ length: 10 }, (_, index) => `l${index + 1}\n`).join(""));
});

test("head -n takes the first lines and adds a final newline", () => {
  assert.equal(kit(["head", "-n", "2"], "a\nb\nc").out, "a\nb\n");
  assert.equal(kit(["head", "-n", "5"], "a\nb").out, "a\nb\n");
  assert.equal(kit(["head", "-n", "0"], "a\nb").out, "");
});

test("head reads a file", () => {
  const f = file("head.txt", "1\n2\n3\n");
  assert.equal(kit(["head", "-n", "1", f]).out, "1\n");
});

test("head rejects a bad number", () => {
  for (const bad of ["x", "-1", "1.5", ""]) {
    const result = kit(["head", "-n", bad], "a\n");
    assert.equal(result.code, 1, bad);
    assert.equal(result.err, `head: invalid number: ${bad}\n`);
    assert.equal(result.out, "");
  }
});
