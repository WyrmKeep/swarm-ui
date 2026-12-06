const { readText, lines } = require("../io");
const { parseOptions } = require("../options");

const COUNT_WIDTH = 4;

function runs(all) {
  const found = [];
  for (const line of all) {
    const last = found[found.length - 1];
    if (last && last.line === line) last.count += 1;
    else found.push({ line, count: 1 });
  }
  return found;
}

function uniq(args, out) {
  const { flags, rest } = parseOptions(args, { flags: ["-c", "-d"], values: [] });
  for (const { line, count } of runs(lines(readText(rest[0])))) {
    if (flags.has("-d") && count < 2) continue;
    const prefix = flags.has("-c") ? `${String(count).padStart(COUNT_WIDTH)} ` : "";
    out.write(prefix + line + "\n");
  }
  return 0;
}

module.exports = uniq;
