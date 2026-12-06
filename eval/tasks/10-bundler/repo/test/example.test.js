const test = require("node:test");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { run } = require("../src/cli");

test("the example project bundles and prints what it should", () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "bundler-"));
  const out = path.join(directory, "out.js");
  const entry = path.join(__dirname, "..", "example", "main.js");
  const messages = [];
  const code = run([entry, out], { write: () => {} }, { write: (text) => messages.push(text) });
  assert.deepEqual(messages, []);
  assert.equal(code, 0);
  const result = spawnSync(process.execPath, [out], { encoding: "utf8" });
  assert.equal(result.stderr, "");
  assert.equal(result.stdout, ["Hello from lib v1.2.0", "Hello from extra v1.2.0 (1)", "loads: 1", ""].join("\n"));
  fs.rmSync(directory, { recursive: true, force: true });
});
