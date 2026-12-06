const fs = require("node:fs");
const { computeInvoice, formatInvoice } = require("./invoice");

function run(argv, stdout, stderr) {
  if (argv.length !== 1) {
    stderr.write("usage: invoice ORDER.json\n");
    return 2;
  }
  let order;
  try {
    order = JSON.parse(fs.readFileSync(argv[0], "utf8"));
  } catch (error) {
    stderr.write(`invoice: cannot read ${argv[0]}\n`);
    return 2;
  }
  stdout.write(formatInvoice(computeInvoice(order)));
  return 0;
}

module.exports = { run };
