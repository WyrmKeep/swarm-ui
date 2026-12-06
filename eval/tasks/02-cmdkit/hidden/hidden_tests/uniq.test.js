const test = require("node:test");
const assert = require("node:assert/strict");
const { kit } = require("./helpers");

test("uniq collapses adjacent duplicates only", () => {
  assert.equal(kit(["uniq"], "a\na\nb\na\na\na\n").out, "a\nb\na\n");
});

test("uniq -c prefixes the run length right-aligned to four", () => {
  assert.equal(kit(["uniq", "-c"], "a\na\nb\nc\nc\nc\n").out, "   2 a\n   1 b\n   3 c\n");
});

test("uniq -d keeps only repeated runs and combines with -c", () => {
  assert.equal(kit(["uniq", "-d"], "a\na\nb\nc\nc\nc\n").out, "a\nc\n");
  assert.equal(kit(["uniq", "-c", "-d"], "a\na\nb\nc\nc\nc\n").out, "   2 a\n   3 c\n");
});

test("uniq is exact about case and spaces and handles empty input", () => {
  assert.equal(kit(["uniq"], "a\nA\na \na \n").out, "a\nA\na \n");
  assert.equal(kit(["uniq"], "").out, "");
});
