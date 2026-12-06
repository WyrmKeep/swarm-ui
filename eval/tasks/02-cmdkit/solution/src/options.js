const { Failure } = require("./failure");

const USAGE_CODE = 2;
const STDIN_NAME = "-";

function parseOptions(args, spec) {
  const flags = new Set();
  const values = new Map();
  const rest = [];
  let index = 0;
  for (; index < args.length; index += 1) {
    const arg = args[index];
    if (!arg.startsWith("-") || arg === STDIN_NAME) break;
    if (spec.flags.includes(arg)) {
      flags.add(arg);
    } else if (spec.values.includes(arg)) {
      index += 1;
      values.set(arg, args[index]);
    } else {
      throw new Failure(`unknown option: ${arg}`, USAGE_CODE);
    }
  }
  rest.push(...args.slice(index));
  return { flags, values, rest };
}

module.exports = { parseOptions };
