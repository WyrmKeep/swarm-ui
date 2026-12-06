const test = require("node:test");
const assert = require("node:assert/strict");
const { logsOf, runProject } = require("./helpers");

test("the entry runs and prints", () => {
  assert.deepEqual(logsOf({ "main.js": 'console.log("hello");' }), ["hello"]);
});

test("a module runs once however many times it is required", () => {
  const files = {
    "main.js": 'require("./a"); require("./b"); require("./a"); const c1 = require("./counter"); const c2 = require("./counter"); console.log(c1 === c2, c1.count());',
    "a.js": 'require("./counter");',
    "b.js": 'require("./counter");',
    "counter.js": "globalThis.loads = (globalThis.loads || 0) + 1; exports.count = () => globalThis.loads;",
  };
  assert.deepEqual(logsOf(files), ["true 1"]);
});

test("modules run depth first in the order of the requires", () => {
  const files = {
    "main.js": 'console.log("main start"); require("./a"); require("./b"); console.log("main end");',
    "a.js": 'console.log("a start"); require("./c"); console.log("a end");',
    "b.js": 'console.log("b start"); require("./c"); console.log("b end");',
    "c.js": 'console.log("c");',
  };
  assert.deepEqual(logsOf(files), ["main start", "a start", "c", "a end", "b start", "b end", "main end"]);
});

test("a require inside a function runs when the function is called", () => {
  const files = {
    "main.js": 'function load() { return require("./lazy"); } console.log("before"); load(); load(); console.log("after");',
    "lazy.js": 'console.log("lazy ran");',
  };
  assert.deepEqual(logsOf(files), ["before", "lazy ran", "after"]);
});

test("exports and module.exports", () => {
  const files = {
    "main.js": 'console.log(typeof require("./fn"), require("./fn")(2), require("./props").a, require("./props").b, JSON.stringify(require("./lost")), require("./reassigned").v);',
    "fn.js": "module.exports = function (x) { return x * 21; };",
    "props.js": "exports.a = 1; module.exports.b = 2;",
    "lost.js": "exports.kept = 1; exports = { gone: true };",
    "reassigned.js": "exports.v = 'old'; module.exports = { v: 'new' };",
  };
  assert.deepEqual(logsOf(files), ["function 42 1 2 {\"kept\":1} new"]);
});

test("exports is module.exports at first and so is this", () => {
  const files = {
    "main.js": 'const m = require("./m"); console.log(m.same, m.thisOk, Object.keys(m).join());',
    "m.js": "exports.same = exports === module.exports; exports.thisOk = this === module.exports;",
  };
  assert.deepEqual(logsOf(files), ["true true same,thisOk"]);
});

test("a change made after the first require is seen by later requires", () => {
  const files = {
    "main.js": 'const a = require("./state"); a.value = 5; a.list.push(1); console.log(require("./state").value, require("./other").read());',
    "state.js": "exports.value = 0; exports.list = [];",
    "other.js": 'exports.read = () => require("./state").list.length + ":" + require("./state").value;',
  };
  assert.deepEqual(logsOf(files), ["5 1:5"]);
});

test("a cycle gets what has been exported so far", () => {
  const files = {
    "main.js": 'const a = require("./a"); console.log("main", a.done, a.seenB);',
    "a.js": 'exports.early = 1; const b = require("./b"); exports.seenB = b.sawEarly; exports.done = true;',
    "b.js": 'const a = require("./a"); exports.sawEarly = a.early + ":" + a.done;',
  };
  assert.deepEqual(logsOf(files), ["main true 1:undefined"]);
});

test("a cycle through module.exports being replaced", () => {
  const files = {
    "main.js": 'const a = require("./a"); const b = require("./b"); console.log(typeof a, typeof b.fromA, b.fromA === a);',
    "a.js": 'const b = require("./b"); module.exports = function a() { return b; };',
    "b.js": 'exports.fromA = require("./a");',
  };
  assert.deepEqual(logsOf(files), ["function object false"]);
});

test("a module requiring itself and a long cycle", () => {
  const files = {
    "main.js": 'require("./a"); console.log("done");',
    "a.js": 'exports.x = 1; require("./a"); require("./b");',
    "b.js": 'require("./c"); exports.y = 2;',
    "c.js": 'require("./a"); require("./b"); console.log("c ran");',
  };
  assert.deepEqual(logsOf(files), ["c ran", "done"]);
});

test("a deep chain of modules", () => {
  const files = { "main.js": 'console.log(require("./m0").depth);' };
  for (let index = 0; index < 150; index++) {
    files[`m${index}.js`] = index === 149 ? "exports.depth = 1;" : `exports.depth = 1 + require("./m${index + 1}").depth;`;
  }
  assert.deepEqual(logsOf(files), ["150"]);
});

test("the top-level variables of a module stay inside it", () => {
  const files = {
    "main.js": 'var shared = "main"; const x = require("./a"); require("./b"); console.log(shared, typeof leaked, typeof globalThis.leaked, x.read());',
    "a.js": 'var shared = "a"; var leaked = 1; exports.read = () => shared;',
    "b.js": 'var shared = "b"; function leaked() {}',
  };
  assert.deepEqual(logsOf(files), ["main undefined undefined a"]);
});

test("strict mode directives work inside a module", () => {
  const files = {
    "main.js": 'console.log(require("./strict").check());',
    "strict.js": '"use strict";\nexports.check = function () { return (function () { return this === undefined; })(); };',
  };
  assert.deepEqual(logsOf(files), ["true"]);
});

test("a source file without a final newline and ending in a line comment", () => {
  const files = { "main.js": 'console.log(require("./a").v);', "a.js": "exports.v = 1; // the end" };
  assert.deepEqual(logsOf(files), ["1"]);
});

test("an error thrown by a module reaches the caller", () => {
  const result = runProject({ "main.js": 'console.log("start"); require("./boom"); console.log("not reached");', "boom.js": 'throw new Error("boom from module");' });
  assert.deepEqual(result.logs, ["start"]);
  assert.equal(result.error.message, "boom from module");
});

test("an error caught by the requiring module", () => {
  const files = {
    "main.js": 'try { require("./boom"); } catch (error) { console.log("caught " + error.message); }',
    "boom.js": 'throw new Error("bad");',
  };
  assert.deepEqual(logsOf(files), ["caught bad"]);
});

test("json modules", () => {
  const files = {
    "main.js": 'const a = require("./d.json"); const b = require("./d"); console.log(a === b, a.name, a.list.length, a.nested.deep[1], a.text, String(a.nothing), a.flag);',
    "d.json": '{"name": "n", "list": [1,2,3], "nested": {"deep": ["x","y"]}, "text": "caf\\u00e9 \\"q\\" \\n line", "nothing": null, "flag": true}',
  };
  assert.deepEqual(logsOf(files), ["true n 3 y café \"q\" \n line null true"]);
});

test("a json module that is an array or a number", () => {
  const files = { "main.js": 'console.log(require("./a.json").join("-"), require("./n.json") + 1, require("./s.json"));', "a.json": "[1, 2, 3]", "n.json": " 41 ", "s.json": '"text"' };
  assert.deepEqual(logsOf(files), ["1-2-3 42 text"]);
});

test("json with a byte order mark", () => {
  const files = { "main.js": 'console.log(require("./d.json").v);', "d.json": Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('{"v": "bom"}')]) };
  assert.deepEqual(logsOf(files), ["bom"]);
});

test("a js file with a byte order mark", () => {
  const files = {
    "main.js": Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('console.log(require("./a").v);')]),
    "a.js": Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('"use strict"; exports.v = "a";')]),
  };
  assert.deepEqual(logsOf(files), ["a"]);
});

test("a json file is not scanned for requires", () => {
  const files = { "main.js": 'console.log(require("./d.json").s);', "d.json": '{"s": "require(\\"./missing\\")"}' };
  assert.deepEqual(logsOf(files), ['require("./missing")']);
});

test("the host require is used for externals, with the request as written", () => {
  const seen = [];
  const files = { "main.js": 'require("alpha"); require("./local"); require("beta/sub");', "local.js": 'require("gamma");' };
  const externals = {};
  for (const name of ["alpha", "beta/sub", "gamma"]) {
    Object.defineProperty(externals, name, { enumerable: true, get() { seen.push(name); return {}; } });
  }
  assert.equal(runProject(files, externals).error, null);
  assert.deepEqual(seen, ["alpha", "gamma", "beta/sub"]);
});
