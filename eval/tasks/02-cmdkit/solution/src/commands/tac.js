const { readText, lines } = require("../io");
const { parseOptions } = require("../options");

function tac(args, out) {
  const { rest } = parseOptions(args, { flags: [], values: [] });
  for (const line of lines(readText(rest[0])).reverse()) out.write(line + "\n");
  return 0;
}

module.exports = tac;
