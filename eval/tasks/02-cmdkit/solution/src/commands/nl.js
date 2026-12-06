const { Failure } = require("../failure");
const { readText, lines } = require("../io");
const { parseOptions } = require("../options");

const DEFAULT_WIDTH = 6;
const DEFAULT_SEPARATOR = "\t";
const WHOLE_NUMBER = /^\d+$/;

function nl(args, out) {
  const { values, rest } = parseOptions(args, { flags: [], values: ["-w", "-s"] });
  let width = DEFAULT_WIDTH;
  if (values.has("-w")) {
    const given = values.get("-w");
    if (given === undefined || !WHOLE_NUMBER.test(given) || Number(given) < 1) {
      throw new Failure(`invalid width: ${given ?? ""}`);
    }
    width = Number(given);
  }
  const separator = values.has("-s") ? values.get("-s") ?? "" : DEFAULT_SEPARATOR;
  let number = 0;
  for (const line of lines(readText(rest[0]))) {
    if (line === "") {
      out.write("\n");
      continue;
    }
    number += 1;
    out.write(`${String(number).padStart(width)}${separator}${line}\n`);
  }
  return 0;
}

module.exports = nl;
