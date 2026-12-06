const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const BIN = path.resolve("bin/todo.js");

function session() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "todo-"));
  const file = path.join(dir, "list.json");
  const todo = (...args) => {
    const result = spawnSync(process.execPath, [BIN, ...args], {
      env: { ...process.env, TODO_FILE: file },
      encoding: "utf8",
    });
    return { code: result.status, out: result.stdout, err: result.stderr };
  };
  return { todo, file };
}

const SEED = [
  { id: 1, text: "buy milk", done: false },
  { id: 2, text: "call bob", done: true },
  { id: 3, text: "write report", done: false },
];
const SEED_INDENT = 2;

function seeded() {
  const s = session();
  fs.writeFileSync(s.file, JSON.stringify({ items: SEED }, null, SEED_INDENT) + "\n");
  return s;
}

test("list keeps its old format", () => {
  const { todo } = seeded();
  assert.equal(todo("list").out, "[ ] 1 buy milk\n[x] 2 call bob\n[ ] 3 write report\n");
});

test("list --open hides done items", () => {
  const { todo } = seeded();
  assert.equal(todo("list", "--open").out, "[ ] 1 buy milk\n[ ] 3 write report\n");
});

test("list --open with nothing open says so", () => {
  const { todo, file } = session();
  fs.writeFileSync(file, JSON.stringify({ items: [{ id: 1, text: "one", done: true }] }));
  assert.equal(todo("list", "--open").out, "nothing to do\n");
});

test("list --json prints one line with the items", () => {
  const { todo } = seeded();
  const result = todo("list", "--json");
  assert.equal(result.code, 0);
  assert.equal(
    result.out,
    '[{"id":1,"text":"buy milk","done":false},{"id":2,"text":"call bob","done":true},{"id":3,"text":"write report","done":false}]\n',
  );
});

test("list --json on an empty list prints []", () => {
  const { todo } = session();
  assert.equal(todo("list", "--json").out, "[]\n");
});

test("--json and --open combine in either order", () => {
  const { todo } = seeded();
  const expected = '[{"id":1,"text":"buy milk","done":false},{"id":3,"text":"write report","done":false}]\n';
  assert.equal(todo("list", "--json", "--open").out, expected);
  assert.equal(todo("list", "--open", "--json").out, expected);
});

test("rm removes an item and reports it", () => {
  const { todo } = seeded();
  const result = todo("rm", "2");
  assert.equal(result.code, 0);
  assert.equal(result.out, "removed 2\n");
  assert.equal(todo("list").out, "[ ] 1 buy milk\n[ ] 3 write report\n");
});

test("rm takes several ids", () => {
  const { todo } = seeded();
  const result = todo("rm", "1", "3");
  assert.equal(result.out, "removed 1\nremoved 3\n");
  assert.equal(todo("list").out, "[x] 2 call bob\n");
});

test("rm with an unknown id still removes the others and exits 1", () => {
  const { todo } = seeded();
  const result = todo("rm", "1", "9", "3");
  assert.equal(result.code, 1);
  assert.equal(result.out, "removed 1\nremoved 3\n");
  assert.equal(result.err, "no such item: 9\n");
  assert.equal(todo("list").out, "[x] 2 call bob\n");
});

test("rm treats a non-number as an unknown id", () => {
  const { todo } = seeded();
  const result = todo("rm", "two");
  assert.equal(result.code, 1);
  assert.equal(result.err, "no such item: two\n");
  assert.equal(todo("list", "--json").out.includes('"id":2'), true);
});

test("rm without ids prints usage", () => {
  const { todo } = seeded();
  const result = todo("rm");
  assert.equal(result.code, 1);
  assert.equal(result.err, "usage: todo rm ID [ID...]\n");
});

test("add gives the highest id plus one after a removal", () => {
  const { todo } = seeded();
  todo("rm", "1");
  assert.equal(todo("add", "next").out, "added 4\n");
  todo("rm", "4");
  assert.equal(todo("add", "again").out, "added 4\n");
});

test("rm leaves the file valid for later commands", () => {
  const { todo, file } = seeded();
  todo("rm", "1", "2", "3");
  assert.deepEqual(JSON.parse(fs.readFileSync(file, "utf8")).items, []);
  assert.equal(todo("list").out, "nothing to do\n");
});
