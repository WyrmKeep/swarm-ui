const fs = require("node:fs");
const path = require("node:path");
const { isRelative, resolveRequest } = require("./resolve");
const { DynamicRequire, findRequires } = require("./scan");

const BYTE_ORDER_MARK = "\uFEFF";
const JSON_EXTENSION = ".json";

class BuildError extends Error {}

function readSource(file) {
  const text = fs.readFileSync(file, "utf8");
  return text.startsWith(BYTE_ORDER_MARK) ? text.slice(BYTE_ORDER_MARK.length) : text;
}

function collect(entry) {
  const root = path.dirname(path.resolve(entry));
  const label = (file) => path.relative(root, file).split(path.sep).join("/");
  const modules = new Map();
  const visit = (file) => {
    if (modules.has(file)) return;
    const source = readSource(file);
    const record = { id: label(file), source, links: {}, json: false };
    modules.set(file, record);
    if (path.extname(file) === JSON_EXTENSION) {
      try {
        record.source = JSON.stringify(JSON.parse(source));
      } catch (error) {
        throw new BuildError(`invalid JSON in ${record.id}`);
      }
      record.json = true;
      return;
    }
    let requests;
    try {
      requests = findRequires(source);
    } catch (error) {
      if (!(error instanceof DynamicRequire)) throw error;
      throw new BuildError(`dynamic require in ${record.id}`);
    }
    for (const request of requests) {
      if (!isRelative(request)) continue;
      const target = resolveRequest(file, request);
      if (target === null) throw new BuildError(`cannot resolve ${request} from ${record.id}`);
      record.links[request] = label(target);
      visit(target);
    }
  };
  visit(path.resolve(entry));
  return { entryId: label(path.resolve(entry)), records: [...modules.values()] };
}

function emitModule(record) {
  const body = record.json ? `module.exports = ${record.source};` : record.source;
  return `${JSON.stringify(record.id)}: [function (module, exports, require) {\n${body}\n}, ${JSON.stringify(record.links)}]`;
}

const RUNTIME = `var cache = {};
var host = typeof require === "function" ? require : undefined;
function load(id) {
  if (cache[id]) return cache[id].exports;
  var module = (cache[id] = { exports: {} });
  var entry = modules[id];
  var links = entry[1];
  function localRequire(request) {
    if (Object.prototype.hasOwnProperty.call(links, request)) return load(links[request]);
    return host(request);
  }
  entry[0].call(module.exports, module, module.exports, localRequire);
  return module.exports;
}`;

function bundle(entry) {
  const { entryId, records } = collect(entry);
  const table = records.map(emitModule).join(",\n");
  return `(function () {\nvar modules = {\n${table}\n};\n${RUNTIME}\nload(${JSON.stringify(entryId)});\n})();\n`;
}

module.exports = { bundle, BuildError };
