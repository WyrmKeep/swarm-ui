const fs = require("node:fs");
const { formatJson, formatText } = require("./format");
const { computeInvoice } = require("./invoice");
const { OrderError, validateOrder } = require("./validate");

const EXIT_OK = 0;
const EXIT_BAD_ORDER = 1;
const EXIT_USAGE = 2;
const JSON_FLAG = "--json";

function run(argv, stdout, stderr) {
  const files = argv.filter((argument) => argument !== JSON_FLAG);
  const wantsJson = files.length !== argv.length;
  if (files.length !== 1 || argv.filter((argument) => argument === JSON_FLAG).length > 1 || files[0].startsWith("--")) {
    stderr.write("usage: invoice ORDER.json [--json]\n");
    return EXIT_USAGE;
  }
  let text;
  try {
    text = fs.readFileSync(files[0], "utf8");
  } catch (error) {
    stderr.write(`invoice: cannot read ${files[0]}\n`);
    return EXIT_USAGE;
  }
  let order;
  try {
    order = JSON.parse(text);
  } catch (error) {
    stderr.write(`invoice: ${files[0]} is not valid JSON\n`);
    return EXIT_BAD_ORDER;
  }
  try {
    validateOrder(order);
  } catch (error) {
    if (!(error instanceof OrderError)) throw error;
    stderr.write(`invoice: ${error.message}\n`);
    return EXIT_BAD_ORDER;
  }
  const invoice = computeInvoice(order);
  stdout.write(wantsJson ? formatJson(invoice) : formatText(invoice));
  return EXIT_OK;
}

module.exports = { run };
