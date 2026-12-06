const { parseBlocks } = require("./blocks");

const LINE_BREAK = /\r\n|\r|\n/;

function render(markdown) {
  return parseBlocks(markdown.split(LINE_BREAK)).join("\n");
}

module.exports = { render };
