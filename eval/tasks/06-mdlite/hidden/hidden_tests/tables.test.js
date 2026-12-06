const test = require("node:test");
const assert = require("node:assert/strict");
const { render } = require("../src/index");

function table(head, rows) {
  const body = rows.length ? ["<tbody>", ...rows, "</tbody>"] : [];
  return ["<table>", "<thead>", head, "</thead>", ...body, "</table>"].join("\n");
}

test("a simple table", () => {
  assert.equal(
    render("| a | b |\n| - | - |\n| 1 | 2 |\n| 3 | 4 |"),
    table("<tr><th>a</th><th>b</th></tr>", ["<tr><td>1</td><td>2</td></tr>", "<tr><td>3</td><td>4</td></tr>"]),
  );
});

test("a table without body rows has no tbody", () => {
  assert.equal(render("| a | b |\n|---|---|"), table("<tr><th>a</th><th>b</th></tr>", []));
});

test("outer pipes are optional", () => {
  const expected = table("<tr><th>a</th><th>b</th></tr>", ["<tr><td>1</td><td>2</td></tr>"]);
  assert.equal(render("a | b\n--- | ---\n1 | 2"), expected);
  assert.equal(render("| a | b\n|--|--\n| 1 | 2"), expected);
  assert.equal(render("a | b |\n-|-|\n1 | 2 |"), expected);
});

test("a table with one column", () => {
  assert.equal(render("| a |\n|---|\n| 1 |"), table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]));
  assert.equal(render("a |\n-|\n1 |"), table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]));
});

test("alignment comes from the colons", () => {
  assert.equal(
    render("| a | b | c | d |\n|:--|--:|:-:|---|\n| 1 | 2 | 3 | 4 |"),
    table(
      '<tr><th style="text-align:left">a</th><th style="text-align:right">b</th><th style="text-align:center">c</th><th>d</th></tr>',
      ['<tr><td style="text-align:left">1</td><td style="text-align:right">2</td><td style="text-align:center">3</td><td>4</td></tr>'],
    ),
  );
});

test("delimiter cells may have any number of dashes and spaces around them", () => {
  assert.equal(
    render("|a|b|\n|  :----  |  ----:  |\n|1|2|"),
    table('<tr><th style="text-align:left">a</th><th style="text-align:right">b</th></tr>', ['<tr><td style="text-align:left">1</td><td style="text-align:right">2</td></tr>']),
  );
});

test("short rows are padded and long rows are cut", () => {
  assert.equal(
    render("| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 | 5 |"),
    table("<tr><th>a</th><th>b</th><th>c</th></tr>", ["<tr><td>1</td><td></td><td></td></tr>", "<tr><td>1</td><td>2</td><td>3</td></tr>"]),
  );
});

test("empty cells", () => {
  assert.equal(render("| a | b |\n|---|---|\n|  | x |\n| y | |"), table("<tr><th>a</th><th>b</th></tr>", ["<tr><td></td><td>x</td></tr>", "<tr><td>y</td><td></td></tr>"]));
});

test("cells are trimmed and are inline text", () => {
  assert.equal(
    render("|  **a**  | `b` |\n|---|---|\n| [x](y) | *z* & <w> |"),
    table("<tr><th><strong>a</strong></th><th><code>b</code></th></tr>", ['<tr><td><a href="y">x</a></td><td><em>z</em> &amp; &lt;w&gt;</td></tr>']),
  );
});

test("a pipe inside a code span still splits the cell", () => {
  assert.equal(render("| `a|b` |\n|---|---|"), table("<tr><th>`a</th><th>b`</th></tr>", []));
});

test("an escaped pipe does not split a cell", () => {
  assert.equal(render("| a \\| b | c |\n|---|---|\n| 1 \\| 2 | `x\\|y` |"), table("<tr><th>a | b</th><th>c</th></tr>", ["<tr><td>1 | 2</td><td><code>x|y</code></td></tr>"]));
  assert.equal(render("| a | b \\|\n|---|---|\n| 1 | 2 \\|"), table("<tr><th>a</th><th>b |</th></tr>", ["<tr><td>1</td><td>2 |</td></tr>"]));
});

test("cell text is escaped", () => {
  assert.equal(render("| a<b | c&d |\n|---|---|\n| \"q\" | e |"), table("<tr><th>a&lt;b</th><th>c&amp;d</th></tr>", ["<tr><td>&quot;q&quot;</td><td>e</td></tr>"]));
});

test("the table ends at a blank line or a line without a pipe", () => {
  assert.equal(
    render("| a |\n|---|\n| 1 |\n\n| 2 |"),
    table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]) + "\n<p>| 2 |</p>",
  );
  assert.equal(render("| a |\n|---|\n| 1 |\ntext"), table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]) + "\n<p>text</p>");
});

test("a table interrupts a paragraph", () => {
  assert.equal(render("intro\n| a |\n|---|\n| 1 |"), "<p>intro</p>\n" + table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]));
});

test("a table can follow and precede other blocks", () => {
  assert.equal(render("# t\n| a |\n|---|"), "<h1>t</h1>\n" + table("<tr><th>a</th></tr>", []));
  assert.equal(render("- x\n| a |\n|---|"), "<ul>\n<li>x</li>\n</ul>\n" + table("<tr><th>a</th></tr>", []));
});

test("a header and a delimiter row with different cell counts are not a table", () => {
  assert.equal(render("| a | b |\n|---|"), "<p>| a | b |\n|---|</p>");
  assert.equal(render("| a |\n|---|---|"), "<p>| a |\n|---|---|</p>");
});

test("a delimiter row must contain a pipe and only dashes and colons", () => {
  assert.equal(render("| a |\n---"), "<p>| a |</p>\n<hr>");
  assert.equal(render("| a | b |\n| - | x |"), "<p>| a | b |\n| - | x |</p>");
  assert.equal(render("| a |\n| :: |"), "<p>| a |\n| :: |</p>");
  assert.equal(render("| a |\n| - - |"), "<p>| a |\n| - - |</p>");
  assert.equal(render("| a |\n|"), "<p>| a |\n|</p>");
});

test("a lone line with pipes is a paragraph", () => {
  assert.equal(render("a | b"), "<p>a | b</p>");
  assert.equal(render("| a | b |"), "<p>| a | b |</p>");
});

test("a table inside a quote", () => {
  assert.equal(render("> | a |\n> |---|\n> | 1 |"), "<blockquote>\n" + table("<tr><th>a</th></tr>", ["<tr><td>1</td></tr>"]) + "\n</blockquote>");
});
