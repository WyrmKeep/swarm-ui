const { Failure } = require("../failure");
const { readText, lines } = require("../io");
const { parseOptions } = require("../options");

const DEFAULT_DELIMITER = "\t";
const SINGLE = /^(\d+)$/;
const RANGE = /^(\d*)-(\d*)$/;

function parseItem(text) {
  const single = SINGLE.exec(text);
  if (single) return { from: Number(single[1]), to: Number(single[1]) };
  const range = RANGE.exec(text);
  if (!range || (range[1] === "" && range[2] === "")) return null;
  return {
    from: range[1] === "" ? 1 : Number(range[1]),
    to: range[2] === "" ? Infinity : Number(range[2]),
  };
}

function parseList(list) {
  return list.split(",").map((text) => {
    const item = parseItem(text);
    if (!item || item.from < 1 || item.to < item.from) throw new Failure(`invalid field list: ${list}`);
    return item;
  });
}

function selected(items, count) {
  const picks = [];
  for (let field = 1; field <= count; field += 1) {
    if (items.some((item) => item.from <= field && field <= item.to)) picks.push(field);
  }
  return picks;
}

function cut(args, out) {
  const { values, rest } = parseOptions(args, { flags: [], values: ["-d", "-f"] });
  if (!values.has("-f")) throw new Failure("you must specify a list of fields");
  const items = parseList(values.get("-f") ?? "");
  const delimiter = values.has("-d") ? values.get("-d") : DEFAULT_DELIMITER;
  for (const line of lines(readText(rest[0]))) {
    if (!line.includes(delimiter)) {
      out.write(line + "\n");
      continue;
    }
    const fields = line.split(delimiter);
    out.write(selected(items, fields.length).map((field) => fields[field - 1]).join(delimiter) + "\n");
  }
  return 0;
}

module.exports = cut;
