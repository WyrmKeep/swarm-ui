const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const BIN = path.resolve("bin/kit.js");
const DIR = fs.mkdtempSync(path.join(os.tmpdir(), "kit-"));

function file(name, text) {
  const full = path.join(DIR, name);
  fs.writeFileSync(full, text);
  return full;
}

function kit(args, input = "") {
  const result = spawnSync(process.execPath, [BIN, ...args], { input, encoding: "utf8" });
  return { code: result.status, out: result.stdout, err: result.stderr };
}

module.exports = { DIR, file, kit };
