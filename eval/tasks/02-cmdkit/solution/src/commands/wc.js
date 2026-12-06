const { readText } = require("../io");
const { parseOptions } = require("../options");

const WORD = /\S+/g;

function count(text) {
  return {
    "-l": text.split("\n").length - 1,
    "-w": (text.match(WORD) || []).length,
    "-c": Buffer.byteLength(text, "utf8"),
  };
}

function wc(args, out) {
  const { flags, rest } = parseOptions(args, { flags: ["-l", "-w", "-c"], values: [] });
  const selected = flags.size === 0 ? ["-l", "-w", "-c"] : ["-l", "-w", "-c"].filter((flag) => flags.has(flag));
  const files = rest.length === 0 ? [undefined] : rest;
  const total = { "-l": 0, "-w": 0, "-c": 0 };
  for (const file of files) {
    const counts = count(readText(file));
    const fields = selected.map((flag) => counts[flag]);
    for (const flag of selected) total[flag] += counts[flag];
    out.write([...fields, ...(file === undefined ? [] : [file])].join(" ") + "\n");
  }
  if (files.length > 1) out.write([...selected.map((flag) => total[flag]), "total"].join(" ") + "\n");
  return 0;
}

module.exports = wc;
