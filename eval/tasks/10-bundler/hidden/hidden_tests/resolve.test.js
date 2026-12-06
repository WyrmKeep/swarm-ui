const test = require("node:test");
const assert = require("node:assert/strict");
const { buildFailure, logsOf } = require("./helpers");

test("a request without an extension finds .js", () => {
  assert.deepEqual(logsOf({ "main.js": 'console.log(require("./a").name);', "a.js": 'exports.name = "a";' }), ["a"]);
});

test("a request with the extension", () => {
  assert.deepEqual(logsOf({ "main.js": 'console.log(require("./a.js").name);', "a.js": 'exports.name = "a";' }), ["a"]);
});

test("a directory resolves to its index.js", () => {
  const files = { "main.js": 'console.log(require("./lib").name, require("./lib/").name);', "lib/index.js": 'exports.name = "lib";' };
  assert.deepEqual(logsOf({ ...files, "main.js": 'console.log(require("./lib").name);' }), ["lib"]);
});

test("a json file with or without its extension", () => {
  const files = { "main.js": 'console.log(require("./data").x, require("./data.json").x);', "data.json": '{"x": 7}' };
  assert.deepEqual(logsOf(files), ["7 7"]);
});

test("a directory resolves to its index.json", () => {
  const files = { "main.js": 'console.log(require("./conf").mode);', "conf/index.json": '{"mode": "fast"}' };
  assert.deepEqual(logsOf(files), ["fast"]);
});

test("the order of the candidates", () => {
  const files = {
    "main.js": 'console.log(require("./a").from, require("./b").from, require("./c").from, require("./d").from);',
    "a.js": 'exports.from = "a.js";',
    "a.json": '{"from": "a.json"}',
    "a/index.js": 'exports.from = "a/index.js";',
    "b.json": '{"from": "b.json"}',
    "b/index.js": 'exports.from = "b/index.js";',
    "c/index.js": 'exports.from = "c/index.js";',
    "c/index.json": '{"from": "c/index.json"}',
    "d": "exports.from = 'plain d';",
    "d.js": 'exports.from = "d.js";',
  };
  assert.deepEqual(logsOf(files), ["a.js b.json c/index.js plain d"]);
});

test("requests go up and down directories from the file that makes them", () => {
  const files = {
    "main.js": 'console.log(require("./one/two/a").path);',
    "one/two/a.js": 'exports.path = "a>" + require("../b").path;',
    "one/b.js": 'exports.path = "b>" + require("../top").path + require("./two/c").path;',
    "one/two/c.js": 'exports.path = ">c";',
    "top.js": 'exports.path = "top";',
  };
  assert.deepEqual(logsOf(files), ["a>b>top>c"]);
});

test("the same request in two directories is two different modules", () => {
  const files = {
    "main.js": 'console.log(require("./x/m").name, require("./y/m").name);',
    "x/m.js": 'exports.name = "x:" + require("./helper").name;',
    "y/m.js": 'exports.name = "y:" + require("./helper").name;',
    "x/helper.js": 'exports.name = "hx";',
    "y/helper.js": 'exports.name = "hy";',
  };
  assert.deepEqual(logsOf(files), ["x:hx y:hy"]);
});

test("one file reached by several spellings is one module", () => {
  const files = {
    "main.js": 'require("./lib/a"); require("./lib/a.js"); require("./lib/../lib/a"); require("./lib/b");',
    "lib/a.js": "globalThis.runs = (globalThis.runs || 0) + 1; console.log('a ran ' + globalThis.runs);",
    "lib/b.js": 'require("./a.js"); require("../lib/a");',
  };
  assert.deepEqual(logsOf(files), ["a ran 1"]);
});

test("a request that is not found", () => {
  const result = buildFailure({ "main.js": 'require("./missing");' });
  assert.equal(result.err, "build: cannot resolve ./missing from main.js\n");
  assert.equal(result.code, 1);
  assert.equal(result.out, "");
  assert.equal(result.written, false);
});

test("file names in messages are relative to the entry directory", () => {
  const result = buildFailure({ "main.js": 'require("./lib/util");', "lib/util.js": 'require("../nowhere/x");' });
  assert.equal(result.err, "build: cannot resolve ../nowhere/x from lib/util.js\n");
});

test("a directory without an index is not found", () => {
  const result = buildFailure({ "main.js": 'require("./lib");', "lib/other.js": "" });
  assert.equal(result.err, "build: cannot resolve ./lib from main.js\n");
});

test("modules above the entry directory are named with ../", () => {
  const result = buildFailure({ "app/main.js": 'require("../shared/x");', "shared/x.js": 'require("./y");' }, "app/main.js");
  assert.equal(result.err, "build: cannot resolve ./y from ../shared/x.js\n");
});

test("non-relative requests are left to the host", () => {
  const files = {
    "main.js": 'const path = require("node:path"); const fs = require("fs"); const mine = require("my-package"); console.log(path.basename("/a/b.txt"), typeof fs.readFileSync, mine.answer);',
  };
  assert.deepEqual(logsOf(files, { "my-package": { answer: 42 } }), ["b.txt function 42"]);
});

test("an unknown external request fails when the bundle runs, not when it is built", () => {
  const result = require("./helpers").runProject({ "main.js": 'console.log("before"); require("no-such-package-anywhere"); console.log("after");' });
  assert.deepEqual(result.logs, ["before"]);
  assert.match(result.error.message, /no-such-package-anywhere/);
});

test("an absolute request is left to the host", () => {
  const result = require("./helpers").runProject({ "main.js": 'require("/definitely/not/here.js");' }, { "/definitely/not/here.js": {} });
  assert.equal(result.error, null);
});
