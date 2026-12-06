const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { kit, DIR } = require("./helpers");

test("cat still works and unknown commands print usage", () => {
  assert.equal(kit(["cat"], "a\nb").out, "a\nb");
  const unknown = kit(["nope"]);
  assert.equal(unknown.code, 2);
  assert.equal(unknown.err, "usage: kit COMMAND [ARGS...]\n");
});

test("a missing file is reported by the command name", () => {
  const missing = path.join(DIR, "missing.txt");
  const result = kit(["tac", missing]);
  assert.equal(result.code, 1);
  assert.equal(result.err, `tac: ${missing}: No such file\n`);
});

test("unknown options exit with 2 and a lone dash is a file name", () => {
  const unknown = kit(["uniq", "-x"], "a\n");
  assert.equal(unknown.code, 2);
  assert.equal(unknown.err, "uniq: unknown option: -x\n");
  const bundled = kit(["wc", "-lw"], "a\n");
  assert.equal(bundled.code, 2);
  assert.equal(bundled.err, "wc: unknown option: -lw\n");
  const dash = kit(["tac", "-"], "a\n");
  assert.equal(dash.code, 1);
  assert.equal(dash.err, "tac: -: No such file\n");
});
