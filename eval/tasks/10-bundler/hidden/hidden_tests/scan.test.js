const test = require("node:test");
const assert = require("node:assert/strict");
const { buildFailure, bundleOf, logsOf, runProject } = require("./helpers");

const LEAF = { "a.js": 'console.log("a ran");' };

test("single quotes, double quotes and spacing", () => {
  const sources = [
    "require('./a');",
    'require("./a");',
    'require( "./a" );',
    "require (\n  './a'\n);",
    "require\t(\t'./a'\t)",
    'const x = require("./a")\n',
    ';require("./a")',
    'if (true) require("./a");',
  ];
  for (const source of sources) {
    assert.deepEqual(logsOf({ "main.js": source, ...LEAF }), ["a ran"], JSON.stringify(source));
  }
});

test("several requires on one line, and requires in expressions", () => {
  const files = {
    "main.js": 'const x = [require("./a"), require("./b")].length + require("./c").value; console.log(x);',
    "a.js": "",
    "b.js": "",
    "c.js": "exports.value = 40;",
  };
  assert.deepEqual(logsOf(files), ["42"]);
});

test("requires inside comments are ignored", () => {
  const files = {
    "main.js": '// require("./missing")\n/* require(\'./missing\') */\n/*\n * require("./missing");\n */\nrequire("./a"); // require("./missing")\n',
    ...LEAF,
  };
  assert.deepEqual(logsOf(files), ["a ran"]);
});

test("requires inside strings are ignored", () => {
  const files = {
    "main.js": "const a = 'require(\"./missing\")'; const b = \"require('./missing')\"; const c = `require(\"./missing\")`; const d = 'it\\'s require(\"./missing\")'; console.log(a.length > 0, c.length > 0, d.length > 0);",
  };
  assert.deepEqual(logsOf(files), ["true true true"]);
});

test("a comment marker inside a string does not start a comment", () => {
  const files = { "main.js": 'const url = "http://x.y/*"; require("./a"); const after = "*/";', ...LEAF };
  assert.deepEqual(logsOf(files), ["a ran"]);
});

test("a quote inside a comment does not start a string", () => {
  const files = { "main.js": "// it's a comment with a quote\n/* don't */\nrequire('./a');", ...LEAF };
  assert.deepEqual(logsOf(files), ["a ran"]);
});

test("escaped quotes inside strings", () => {
  const files = { "main.js": "const s = \"a \\\" require('./missing')\"; const t = 'b \\' require(\"./missing\")'; require('./a');", ...LEAF };
  assert.deepEqual(logsOf(files), ["a ran"]);
});

test("things that look like require but are not calls", () => {
  const source = [
    'const o = { require: function () { return 1; } };',
    'o.require("./missing");',
    'o . require("./missing");'.replace(" . ", "."),
    'function myrequire() {} myrequire("./missing");',
    "function $require() {} $require('./missing');",
    "function _require() {} _require('./missing');",
    "function require2() {} require2('./missing');",
    "function requirement() {} requirement('./missing');",
    "function Xrequire() {} Xrequire('./missing');",
    'var r = typeof require; var p = require.resolve; var q = require.cache;',
    'console.log("done");',
  ].join("\n");
  const result = runProject({ "main.js": source });
  assert.equal(result.error, null);
  assert.deepEqual(result.logs, ["done"]);
});

test("a require that is followed by something else is not a call", () => {
  const files = { "main.js": 'const require2 = null; var x = { require: 1 }; console.log(x.require);' };
  assert.deepEqual(logsOf(files), ["1"]);
});

test("a dynamic require fails the build", () => {
  const sources = ["require(name);", 'require("./a" + suffix);', "require();", "require(`./a`);", 'require(("./a"));', 'require("./a", 1);', "require(a.b);", "require(42);"];
  for (const source of sources) {
    const result = buildFailure({ "main.js": source, ...LEAF });
    assert.equal(result.err, "build: dynamic require in main.js\n", source);
    assert.equal(result.code, 1);
    assert.equal(result.written, false);
  }
});

test("a dynamic require is named by its file", () => {
  const result = buildFailure({ "main.js": 'require("./lib/x");', "lib/x.js": "require(variable);" });
  assert.equal(result.err, "build: dynamic require in lib/x.js\n");
});

test("a dynamic require in a comment or a string is nothing", () => {
  const files = { "main.js": '// require(x)\n/* require(y) */\nconst s = "require(z)"; console.log("ok");' };
  assert.deepEqual(logsOf(files), ["ok"]);
});

test("all calls count, wherever they are", () => {
  const files = {
    "main.js": 'function later() { return require("./a"); }\nif (false) { require("./b"); }\nconsole.log("main ran");',
    "a.js": 'console.log("a ran");',
    "b.js": 'console.log("b ran");',
  };
  assert.deepEqual(logsOf(files), ["main ran"]);
  assert.match(bundleOf(files), /b ran/);
});

test("an unresolvable call is an error even if it never runs", () => {
  const result = buildFailure({ "main.js": 'if (false) { require("./missing"); }' });
  assert.equal(result.err, "build: cannot resolve ./missing from main.js\n");
});

test("the first failure wins, depth first, in the order of the requires", () => {
  const files = {
    "main.js": 'require("./first"); require("./missing-second");',
    "first.js": 'require("./deep");',
    "deep.js": "require(oops);",
  };
  assert.equal(buildFailure(files).err, "build: dynamic require in deep.js\n");
  const other = { ...files, "deep.js": "" };
  assert.equal(buildFailure(other).err, "build: cannot resolve ./missing-second from main.js\n");
});

test("a file is checked before its own requires are followed", () => {
  const files = { "main.js": 'require("./missing"); require(dynamic);' };
  assert.equal(buildFailure(files).err, "build: dynamic require in main.js\n");
});

test("a division sign and a lone slash are not comments", () => {
  const files = { "main.js": 'const x = 10 / 2 / 5; require("./a"); console.log(x);', ...LEAF };
  assert.deepEqual(logsOf(files), ["a ran", "1"]);
});
