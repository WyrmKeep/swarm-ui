const { readText } = require("../io");

function cat(args, out) {
  const files = args.length === 0 ? [undefined] : args;
  for (const file of files) out.write(readText(file));
  return 0;
}

module.exports = cat;
