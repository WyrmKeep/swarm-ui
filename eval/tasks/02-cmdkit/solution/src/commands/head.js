const { Failure } = require("../failure");
const { readText, lines } = require("../io");
const { parseOptions } = require("../options");

const DEFAULT_LINES = 10;
const WHOLE_NUMBER = /^\d+$/;

function head(args, out) {
  const { values, rest } = parseOptions(args, { flags: [], values: ["-n"] });
  let limit = DEFAULT_LINES;
  if (values.has("-n")) {
    const given = values.get("-n");
    if (given === undefined || !WHOLE_NUMBER.test(given)) throw new Failure(`invalid number: ${given ?? ""}`);
    limit = Number(given);
  }
  for (const line of lines(readText(rest[0])).slice(0, limit)) out.write(line + "\n");
  return 0;
}

module.exports = head;
