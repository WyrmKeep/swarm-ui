# bundler: the bundle does not build, then does not run, then prints the wrong thing

`bundler` is a tiny tool (Node 20 or later, no dependencies) that packs a CommonJS program into one file: `node bin/build.js ENTRY OUT` follows the `require` calls of `ENTRY` and writes a single script `OUT` that runs the program as `node ENTRY` would. `example/` is a small project to try it on. Today the tool fails on `example/main.js`. Make the tool behave as described below, so that the example passes (`node --test test/` builds it, runs the bundle and compares what it prints) and so does any other project. Keep the file layout, the command line and the exported names: `src/cli.js` exports `run(argv, stdout, stderr)` (returns the exit code and writes to the streams with `write(text)`), `src/bundle.js` exports `bundle(entryPath)` (returns the text of the bundle) and the error class `BuildError`.

## What the tool does

**Modules.** The entry file and every file it reaches through relative requires. A request is relative when it starts with `./` or `../`. All other requests (`fs`, `node:path`, `lodash`, `/abs/path`) are left alone: they are not looked up at build time and, when the bundle runs, they are served by the host's `require` function (the bundle calls `require(request)` of the environment it runs in, with the request as written).

**Resolution.** A relative request is resolved from the directory of the file that makes it. The first of these candidates that is an existing file wins: the path exactly as written, then `PATH.js`, `PATH.json`, `PATH/index.js`, `PATH/index.json`. If none is a file the build fails with `cannot resolve REQUEST from FILE`. `FILE` and the other file names in messages are paths relative to the directory of the entry file, with `/` as separator (`lib/util.js`, `../shared/x.js`); the entry is `main.js` for `example/main.js`. A file reached by two different spellings is one module.

**Finding requires.** The source is scanned (not run) for calls of the form `require(` + optional whitespace + a string literal in single or double quotes + optional whitespace + `)`. Whitespace includes line breaks. The scan skips line comments, block comments and string literals (`"require('./x')"` is just a string, and so is the text of a template literal, which is skipped as a whole). A `require` is a call only when the character before it is not a letter, digit, `_`, `$` or `.` and the character after the word is not one of the first four either: `obj.require("./x")`, `myrequire("./x")`, `$require("./x")` and `requirement("./x")` are not calls, and neither is `require.resolve("./x")` or a `require` that is not followed by `(`. A call whose argument is anything else (`require(name)`, `require("./a" + b)`, `require()`, a template literal) fails the build with `dynamic require in FILE`. Regular expression literals are not supported. All calls in a file count, wherever they are: one inside a function, or after `if (false)`, is bundled (and an unresolvable one fails the build) even if it never runs.

**JSON.** A resolved file whose name ends in `.json` is a JSON module: its value is the parsed JSON (the text must parse, otherwise the build fails with `invalid JSON in FILE`). A UTF-8 byte order mark at the start of any file is ignored.

**The bundle.** It is one script that runs under Node (as a file, `node out.js`) and in any JavaScript environment that has a `require` function to hand for the external requests. It runs the entry module, and each module behaves as it would under Node:
- a module has `module`, `exports` and `require` in scope; `exports` is `module.exports` at first; `this` at the top level of a module is `module.exports`; the value of `require(request)` for a bundled module is that module's `module.exports` at that moment;
- a module runs once, the first time it is required, and later requires get the same `module.exports` (so a value assigned to `module.exports` and one that is changed later are both seen), also from other modules and in other directories;
- a module that requires one that is still running (a cycle) gets what that module has exported so far;
- the top-level variables of a module are not visible to other modules or to the environment (a module is a function body);
- an error thrown by a module reaches the caller of the bundle unchanged.

The bundle holds only the modules that are reachable, and the same project gives the same text on every run and in every directory: the bundle contains no absolute path of the machine it was built on.

**Command line.** `build ENTRY OUT` writes `OUT` and prints nothing, exit code 0. A build failure prints `build: MESSAGE` to standard error, exits with 1 and writes no `OUT`. The wrong number of arguments prints `usage: build ENTRY OUT` to standard error and exits with 2; so does an `ENTRY` that is not a file (`build: cannot read ENTRY`) and an `OUT` that cannot be written (`build: cannot write OUT`). The first failure found wins; modules are visited in the order of their requires, depth first, and a module is checked (JSON parsed, requires scanned) before its own requires are followed.

## The example

```
$ node bin/build.js example/main.js out.js
build: cannot resolve ./lib from main.js
```

When the tool works, `node out.js` prints:

```
Hello from lib v1.2.0
Hello from extra v1.2.0 (1)
loads: 1
```
