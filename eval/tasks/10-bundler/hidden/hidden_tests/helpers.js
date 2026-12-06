const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const vm = require("node:vm");
const { bundle } = require("../src/bundle");
const { run } = require("../src/cli");

const ROOT = path.join(__dirname, "..");

function writeProject(files) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "bundler-"));
  for (const [name, content] of Object.entries(files)) {
    const file = path.join(directory, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, content);
  }
  return directory;
}

function removeProject(directory) {
  fs.rmSync(directory, { recursive: true, force: true });
}

function withProject(files, callback) {
  const directory = writeProject(files);
  try {
    return callback(directory);
  } finally {
    removeProject(directory);
  }
}

function bundleOf(files, entry = "main.js") {
  return withProject(files, (directory) => bundle(path.join(directory, entry)));
}

function execute(code, externals = {}) {
  const logs = [];
  const context = vm.createContext({
    require: (request) => {
      if (Object.hasOwn(externals, request)) return externals[request];
      return require(request);
    },
    console: { log: (...parts) => logs.push(parts.join(" ")) },
  });
  let error = null;
  try {
    vm.runInContext(code, context);
  } catch (caught) {
    error = caught;
  }
  return { logs, error };
}

function runProject(files, externals, entry = "main.js") {
  return execute(bundleOf(files, entry), externals);
}

function logsOf(files, externals) {
  const result = runProject(files, externals);
  if (result.error) throw result.error;
  return result.logs;
}

function capture() {
  let text = "";
  return { write: (chunk) => (text += chunk), text: () => text };
}

function cli(argv, cwd) {
  const out = capture();
  const err = capture();
  const previous = process.cwd();
  if (cwd) process.chdir(cwd);
  try {
    const code = run(argv, out, err);
    return { code, out: out.text(), err: err.text() };
  } finally {
    process.chdir(previous);
  }
}

function buildFailure(files, entry = "main.js") {
  return withProject(files, (directory) => {
    const target = path.join(directory, "out.bundle.js");
    const result = cli([path.join(directory, entry), target]);
    return { ...result, written: fs.existsSync(target) };
  });
}

module.exports = { ROOT, writeProject, removeProject, withProject, bundleOf, execute, runProject, logsOf, cli, buildFailure };
