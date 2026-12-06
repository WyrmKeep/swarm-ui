const meta = require('./data.json');

exports.title = (name) => "Hello from " + name + " v" + meta.version;
