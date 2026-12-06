const fs = require("node:fs");
const path = require("node:path");

const SUFFIXES = ["", ".js", ".json", "/index.js", "/index.json"];

function isFile(file) {
  return fs.existsSync(file) && fs.statSync(file).isFile();
}

function isRelative(request) {
  return request.startsWith("./") || request.startsWith("../");
}

function resolveRequest(fromFile, request) {
  const base = path.resolve(path.dirname(fromFile), request);
  for (const suffix of SUFFIXES) {
    const candidate = base + suffix;
    if (isFile(candidate)) return candidate;
  }
  return null;
}

module.exports = { isRelative, resolveRequest };
