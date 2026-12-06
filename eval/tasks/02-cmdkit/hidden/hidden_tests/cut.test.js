const test = require("node:test");
const assert = require("node:assert/strict");
const { kit, file } = require("./helpers");

test("cut selects single fields", () => {
  assert.equal(kit(["cut", "-d", ",", "-f", "2"], "a,b,c\nd,e,f\n").out, "b\ne\n");
});

test("cut selects lists and ranges in ascending order without repeats", () => {
  assert.equal(kit(["cut", "-d", ",", "-f", "3,1"], "a,b,c,d\n").out, "a,c\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "2-3"], "a,b,c,d\n").out, "b,c\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "3-"], "a,b,c,d\n").out, "c,d\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "-2"], "a,b,c,d\n").out, "a,b\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "1-3,2-4,2"], "a,b,c,d,e\n").out, "a,b,c,d\n");
});

test("cut uses a tab by default and keeps empty fields", () => {
  assert.equal(kit(["cut", "-f", "2"], "a\t\tc\n").out, "\n");
  assert.equal(kit(["cut", "-d", ":", "-f", "1,3"], "a::c\n").out, "a:c\n");
});

test("cut leaves lines without the delimiter alone and handles missing fields", () => {
  assert.equal(kit(["cut", "-d", ",", "-f", "2"], "plain\na,b\n").out, "plain\nb\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "5"], "a,b\n").out, "\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "2,9"], "a,b\n").out, "b\n");
});

test("cut reads a file", () => {
  const f = file("cut.csv", "x,y\n1,2\n");
  assert.equal(kit(["cut", "-d", ",", "-f", "2", f]).out, "y\n2\n");
});

test("cut needs a list and rejects malformed ones", () => {
  const none = kit(["cut", "-d", ","], "a\n");
  assert.equal(none.code, 1);
  assert.equal(none.err, "cut: you must specify a list of fields\n");
  for (const bad of ["0", "a", "", "-", "3-2", "1,,2", "1-2-3", "-0", "1.5"]) {
    const result = kit(["cut", "-d", ",", "-f", bad], "a,b\n");
    assert.equal(result.code, 1, bad);
    assert.equal(result.err, `cut: invalid field list: ${bad}\n`);
  }
});
