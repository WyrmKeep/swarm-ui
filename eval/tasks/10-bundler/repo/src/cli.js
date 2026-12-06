const fs = require("node:fs");
const { BuildError, bundle } = require("./bundle");

const EXIT_OK = 0;
const EXIT_BUILD_ERROR = 1;
const EXIT_USAGE = 2;
const ARGUMENT_COUNT = 2;

function run(argv, stdout, stderr) {
  if (argv.length !== ARGUMENT_COUNT) {
    stderr.write("usage: build ENTRY OUT\n");
    return EXIT_USAGE;
  }
  const [entry, out] = argv;
  if (!fs.existsSync(entry) || !fs.statSync(entry).isFile()) {
    stderr.write(`build: cannot read ${entry}\n`);
    return EXIT_USAGE;
  }
  let code;
  try {
    code = bundle(entry);
  } catch (error) {
    if (!(error instanceof BuildError)) throw error;
    stderr.write(`build: ${error.message}\n`);
    return EXIT_BUILD_ERROR;
  }
  try {
    fs.writeFileSync(out, code);
  } catch (error) {
    stderr.write(`build: cannot write ${out}\n`);
    return EXIT_USAGE;
  }
  return EXIT_OK;
}

module.exports = { run };
