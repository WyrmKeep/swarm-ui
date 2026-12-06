#!/usr/bin/env node
const { main } = require("../src/main");

process.exitCode = main(process.argv.slice(2), process.stdout, process.stderr);
