const test = require("node:test");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { ROOT, bundleOf, cli, removeProject, withProject, writeProject } = require("./helpers");

const PROJECT = {
  "main.js": 'const a = require("./lib/a"); const data = require("./data.json"); console.log(a.name, data.v);',
  "lib/a.js": 'exports.name = "a" + require("./b").name;',
  "lib/b.js": 'exports.name = "b";',
  "data.json": '{"v": 1}',
  "unused.js": 'console.log("UNREACHABLE_MARKER");',
  "lib/unused-too.js": 'exports.x = "ANOTHER_UNREACHABLE_MARKER";',
};

test("modules that are not reachable are not in the bundle", () => {
  const code = bundleOf(PROJECT);
  assert.ok(code.includes('"a" + require("./b")'), "reachable source is in");
  assert.ok(!code.includes("UNREACHABLE_MARKER"));
  assert.ok(!code.includes("ANOTHER_UNREACHABLE_MARKER"));
});

test("the same project gives the same bundle every time", () => {
  assert.equal(bundleOf(PROJECT), bundleOf(PROJECT));
});

test("the bundle does not depend on where the project is", () => {
  const first = writeProject(PROJECT);
  const second = writeProject({ ...PROJECT, "extra-file-only-in-second.txt": "x" });
  try {
    const one = require("../src/bundle").bundle(path.join(first, "main.js"));
    const two = require("../src/bundle").bundle(path.join(second, "main.js"));
    assert.equal(one, two);
    assert.ok(!one.includes(first));
    assert.ok(!one.includes(path.dirname(first)));
    assert.ok(!one.includes(os.tmpdir()));
  } finally {
    removeProject(first);
    removeProject(second);
  }
});

test("the order of the files on disk does not matter", () => {
  const reversed = Object.fromEntries(Object.entries(PROJECT).reverse());
  assert.equal(bundleOf(PROJECT), bundleOf(reversed));
});

test("the entry may be in a subdirectory and be given as a relative path", () => {
  withProject({ "app/main.js": 'console.log(require("../shared/x").v);', "shared/x.js": "exports.v = 7;" }, (directory) => {
    const target = path.join(directory, "out.js");
    const result = cli(["app/main.js", target], directory);
    assert.deepEqual([result.code, result.out, result.err], [0, "", ""]);
    const ran = spawnSync(process.execPath, [target], { encoding: "utf8" });
    assert.equal(ran.stdout, "7\n");
  });
});

test("build ENTRY OUT writes a script that runs under node", () => {
  withProject(PROJECT, (directory) => {
    const target = path.join(directory, "out.js");
    const result = cli([path.join(directory, "main.js"), target]);
    assert.deepEqual([result.code, result.out, result.err], [0, "", ""]);
    const ran = spawnSync(process.execPath, [target], { encoding: "utf8", cwd: os.tmpdir() });
    assert.equal(ran.status, 0, ran.stderr);
    assert.equal(ran.stdout, "ab 1\n");
    assert.equal(fs.readFileSync(target, "utf8"), require("../src/bundle").bundle(path.join(directory, "main.js")));
  });
});

test("bin/build.js is the same command", () => {
  withProject(PROJECT, (directory) => {
    const target = path.join(directory, "out.js");
    const built = spawnSync(process.execPath, [path.join(ROOT, "bin", "build.js"), path.join(directory, "main.js"), target], { encoding: "utf8" });
    assert.equal(built.status, 0, built.stderr);
    assert.equal(built.stdout, "");
    assert.equal(spawnSync(process.execPath, [target], { encoding: "utf8" }).stdout, "ab 1\n");
    const bad = spawnSync(process.execPath, [path.join(ROOT, "bin", "build.js")], { encoding: "utf8" });
    assert.equal(bad.status, 2);
    assert.equal(bad.stderr, "usage: build ENTRY OUT\n");
  });
});

test("usage errors", () => {
  for (const argv of [[], ["a"], ["a", "b", "c"]]) {
    const result = cli(argv);
    assert.equal(result.code, 2);
    assert.equal(result.out, "");
    assert.equal(result.err, "usage: build ENTRY OUT\n");
  }
});

test("an entry that is not a file", () => {
  withProject({ "dir/x.js": "" }, (directory) => {
    for (const entry of [path.join(directory, "missing.js"), path.join(directory, "dir")]) {
      const result = cli([entry, path.join(directory, "out.js")]);
      assert.deepEqual([result.code, result.out, result.err], [2, "", `build: cannot read ${entry}\n`]);
      assert.equal(fs.existsSync(path.join(directory, "out.js")), false);
    }
  });
});

test("an output that cannot be written", () => {
  withProject({ "main.js": "" }, (directory) => {
    const target = path.join(directory, "no-such-dir", "out.js");
    const result = cli([path.join(directory, "main.js"), target]);
    assert.deepEqual([result.code, result.out, result.err], [2, "", `build: cannot write ${target}\n`]);
  });
});

test("a failed build leaves no output and does not touch an old one", () => {
  withProject({ "main.js": 'require("./missing");' }, (directory) => {
    const target = path.join(directory, "out.js");
    fs.writeFileSync(target, "old content");
    const result = cli([path.join(directory, "main.js"), target]);
    assert.equal(result.code, 1);
    assert.equal(result.err, "build: cannot resolve ./missing from main.js\n");
    assert.equal(fs.readFileSync(target, "utf8"), "old content");
  });
});

test("invalid json", () => {
  withProject({ "main.js": 'require("./d.json");', "d.json": "{not json" }, (directory) => {
    const result = cli([path.join(directory, "main.js"), path.join(directory, "out.js")]);
    assert.deepEqual([result.code, result.out, result.err], [1, "", "build: invalid JSON in d.json\n"]);
  });
  withProject({ "main.js": 'require("./lib/x");', "lib/x.js": 'require("../bad");', "bad.json": "" }, (directory) => {
    const result = cli([path.join(directory, "main.js"), path.join(directory, "out.js")]);
    assert.equal(result.err, "build: invalid JSON in bad.json\n");
  });
});

test("invalid json is found before the requires after it are followed", () => {
  withProject({ "main.js": 'require("./bad.json"); require("./missing");', "bad.json": "[" }, (directory) => {
    const result = cli([path.join(directory, "main.js"), path.join(directory, "out.js")]);
    assert.equal(result.err, "build: invalid JSON in bad.json\n");
  });
});

test("a big project builds and runs quickly", () => {
  const files = { "main.js": "let total = 0;\n" };
  for (let index = 0; index < 300; index++) {
    files["main.js"] += `total += require("./m/f${index}").value;\n`;
    files[`m/f${index}.js`] = `exports.value = ${index};\n` + "// filler line\n".repeat(50);
  }
  files["main.js"] += "console.log(total);\n";
  const started = Date.now();
  const result = require("./helpers").runProject(files);
  assert.equal(result.error, null);
  assert.deepEqual(result.logs, [String((299 * 300) / 2)]);
  assert.ok(Date.now() - started < 5000);
});
