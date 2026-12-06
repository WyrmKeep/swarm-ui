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
  const open = args.includes("--open");
  const json = args.includes("--json");
  const items = load(env).items.filter((item) => !open || !item.done);
  if (json) {
    const shaped = items.map((item) => ({ id: item.id, text: item.text, done: item.done }));
    out.write(JSON.stringify(shaped) + "\n");
    return 0;
  }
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

function rm(args, env, out, err) {
  if (args.length === 0) {
    err.write("usage: todo rm ID [ID...]\n");
    return 1;
  }
  const data = load(env);
  let code = 0;
  for (const arg of args) {
    const at = data.items.findIndex((candidate) => String(candidate.id) === arg);
    if (at === -1) {
      err.write(`no such item: ${arg}\n`);
      code = 1;
      continue;
    }
    data.items.splice(at, 1);
    out.write(`removed ${arg}\n`);
  }
  save(env, data);
  return code;
}

const COMMANDS = { add, list, done, rm };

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
