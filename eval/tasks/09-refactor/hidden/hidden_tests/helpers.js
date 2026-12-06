const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { run } = require("../src/cli");

const ROOT = path.join(__dirname, "..");

function capture() {
  let text = "";
  return { write: (chunk) => (text += chunk), text: () => text };
}

function execute(argv) {
  const out = capture();
  const err = capture();
  const code = run(argv, out, err);
  return { code, out: out.text(), err: err.text() };
}

function withFile(content, callback) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "invoice-"));
  const file = path.join(directory, "order.json");
  fs.writeFileSync(file, typeof content === "string" ? content : JSON.stringify(content));
  try {
    return callback(file);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}

function invoice(order, ...flags) {
  return withFile(order, (file) => execute([file, ...flags]));
}

function asJson(order) {
  const result = invoice(order, "--json");
  if (result.code !== 0) throw new Error(`exit ${result.code}: ${result.err}`);
  return JSON.parse(result.out);
}

function order(items, extra = {}) {
  return { customer: "Test", items: items.map(([qty, price], index) => ({ sku: `S${index + 1}`, qty, price })), ...extra };
}

module.exports = { ROOT, execute, withFile, invoice, asJson, order };
