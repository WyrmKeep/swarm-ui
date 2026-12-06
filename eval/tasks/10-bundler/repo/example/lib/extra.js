const util = require("./util");
const counter = require("./counter");

exports.describe = () => util.title("extra") + " (" + counter.loads() + ")";
