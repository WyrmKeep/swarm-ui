const { Failure } = require("./failure");

const USAGE_CODE = 2;

const COMMANDS = {
  cat: require("./commands/cat"),
};

function main(argv, out, err) {
  const [name, ...args] = argv;
  const command = COMMANDS[name];
  if (!command) {
    err.write("usage: kit COMMAND [ARGS...]\n");
    return USAGE_CODE;
  }
  try {
    return command(args, out);
  } catch (error) {
    if (!(error instanceof Failure)) throw error;
    err.write(`${name}: ${error.message}\n`);
    return error.code;
  }
}

module.exports = { main };
