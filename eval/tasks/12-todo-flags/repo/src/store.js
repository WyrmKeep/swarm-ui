const fs = require("node:fs");

const DEFAULT_FILE = "todo.json";
const INDENT = 2;

function path(env) {
  return env.TODO_FILE || DEFAULT_FILE;
}

function load(env) {
  const file = path(env);
  if (!fs.existsSync(file)) return { items: [] };
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

function save(env, data) {
  fs.writeFileSync(path(env), JSON.stringify(data, null, INDENT) + "\n");
}

module.exports = { load, save };
