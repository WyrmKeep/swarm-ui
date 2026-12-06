const lib = require("./lib");
const extra = require("./lib/extra.js");

console.log(lib.describe());
console.log(extra.describe());
console.log("loads: " + lib.loads());
