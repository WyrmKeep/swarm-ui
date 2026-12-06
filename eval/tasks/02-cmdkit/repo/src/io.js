const fs = require("node:fs");
const { Failure } = require("./failure");

const STDIN_FD = 0;

function readText(file) {
  try {
    return fs.readFileSync(file === undefined ? STDIN_FD : file, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") throw new Failure(`${file}: No such file`);
    throw error;
  }
}

function lines(text) {
  if (text === "") return [];
  const parts = text.split("\n");
  if (parts[parts.length - 1] === "") parts.pop();
  return parts;
}

module.exports = { readText, lines };
