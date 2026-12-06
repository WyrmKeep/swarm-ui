const test = require("node:test");
const assert = require("node:assert/strict");
const { render } = require("../src/index");

test("a heading and a paragraph", () => {
  assert.equal(render("# Title\n\nSome *text* here."), "<h1>Title</h1>\n<p>Some <em>text</em> here.</p>");
});

test("an empty document", () => {
  assert.equal(render(""), "");
});

test("a link and a code span", () => {
  assert.equal(render("[a](b) `c`"), '<p><a href="b">a</a> <code>c</code></p>');
});
