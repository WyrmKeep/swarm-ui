const { load, save } = require("./store");

function nextId(items) {
  return items.reduce((highest, item) => Math.max(highest, item.id), 0) + 1;
}

function line(item) {
  return `${item.done ? "[x]" : "[ ]"} ${item.id} ${item.text}`;
}

function add(args, env, out) {
  const data = load(env);
  const item = { id: nextId(data.items), text: args.join(" "), done: false };
  data.items.push(item);
  save(env, data);
  out.write(`added ${item.id}\n`);
  return 0;
}

function list(args, env, out) {
  const { items } = load(env);
  if (items.length === 0) {
    out.write("nothing to do\n");
    return 0;
  }
  for (const item of items) out.write(line(item) + "\n");
  return 0;
}

function done(args, env, out, err) {
  const data = load(env);
  const item = data.items.find((candidate) => String(candidate.id) === args[0]);
  if (!item) {
    err.write(`no such item: ${args[0]}\n`);
    return 1;
  }
  item.done = true;
  save(env, data);
  out.write(`done ${item.id}\n`);
  return 0;
}

const COMMANDS = { add, list, done };

function run(argv, env, out, err) {
  const [name, ...args] = argv;
  const command = COMMANDS[name];
  if (!command) {
    err.write("usage: todo add|list|done|rm\n");
    return 1;
  }
  return command(args, env, out, err);
}

module.exports = { run };
