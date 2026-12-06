const test = require("node:test");
const assert = require("node:assert/strict");
const { kit, file } = require("./helpers");

test("wc prints lines, words and bytes", () => {
  assert.equal(kit(["wc"], "one two\nthree\n").out, "2 3 14\n");
});

test("wc counts a final line without a newline as zero lines but counts its words", () => {
  assert.equal(kit(["wc"], "a b c").out, "0 3 5\n");
});

test("wc selects counts and keeps the fixed order", () => {
  assert.equal(kit(["wc", "-c", "-l"], "ab cd\nef\n").out, "2 9\n");
  assert.equal(kit(["wc", "-w"], "ab  cd \n\n ef\n").out, "3\n");
});

test("wc counts bytes, not characters", () => {
  assert.equal(kit(["wc", "-c"], "h\u00e9llo \u20ac\n").out, "11\n");
});

test("wc names the file and totals several files", () => {
  const a = file("wc-a.txt", "x y\n");
  const b = file("wc-b.txt", "z\nw\nv\n");
  assert.equal(kit(["wc", a]).out, `1 2 4 ${a}\n`);
  assert.equal(kit(["wc", "-l", a, b]).out, `1 ${a}\n3 ${b}\n4 total\n`);
});

test("wc of an empty input", () => {
  assert.equal(kit(["wc"], "").out, "0 0 0\n");
});
