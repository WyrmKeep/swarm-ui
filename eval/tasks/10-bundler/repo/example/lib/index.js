const util = require('./util');
const counter = require('./counter');

exports.describe = () => util.title("lib");
exports.loads = () => counter.loads();
