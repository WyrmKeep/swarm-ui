const test = require("node:test");
const assert = require("node:assert/strict");
const { render } = require("../src/index");

test("a README-like document", () => {
  const source = [
    "# mdlite",
    "",
    "A *small* renderer, see [the docs](https://x.y/docs \"Docs\") & `render()`.",
    "",
    "## Install",
    "",
    "```sh",
    "npm install mdlite --save",
    "echo '<done>'",
    "```",
    "",
    "## Options",
    "",
    "| Name | Type | Default |",
    "|:-----|:----:|--------:|",
    "| `tables` | boolean | `true` |",
    "| `breaks` | boolean | `false` |",
    "",
    "- first",
    "- second with **bold**",
    "  and a second line",
    "",
    "1. one",
    "2. two",
    "",
    "> Note: this is *only* a subset.",
    ">",
    "> ---",
    "",
    "---",
    "",
    "The end.",
  ].join("\n");
  const html = [
    "<h1>mdlite</h1>",
    '<p>A <em>small</em> renderer, see <a href="https://x.y/docs" title="Docs">the docs</a> &amp; <code>render()</code>.</p>',
    "<h2>Install</h2>",
    '<pre><code class="language-sh">npm install mdlite --save',
    "echo '&lt;done&gt;'",
    "</code></pre>",
    "<h2>Options</h2>",
    "<table>",
    "<thead>",
    '<tr><th style="text-align:left">Name</th><th style="text-align:center">Type</th><th style="text-align:right">Default</th></tr>',
    "</thead>",
    "<tbody>",
    '<tr><td style="text-align:left"><code>tables</code></td><td style="text-align:center">boolean</td><td style="text-align:right"><code>true</code></td></tr>',
    '<tr><td style="text-align:left"><code>breaks</code></td><td style="text-align:center">boolean</td><td style="text-align:right"><code>false</code></td></tr>',
    "</tbody>",
    "</table>",
    "<ul>",
    "<li>first</li>",
    "<li>second with <strong>bold</strong>",
    "and a second line</li>",
    "</ul>",
    "<ol>",
    "<li>one</li>",
    "<li>two</li>",
    "</ol>",
    "<blockquote>",
    "<p>Note: this is <em>only</em> a subset.</p>",
    "<hr>",
    "</blockquote>",
    "<hr>",
    "<p>The end.</p>",
  ].join("\n");
  assert.equal(render(source), html);
});

test("the same document with other line endings", () => {
  const source = "# a\r\n\r\n- b\r\n- c\r\n\r\n```\r\nx\r\n```\r\n";
  assert.equal(render(source), "<h1>a</h1>\n<ul>\n<li>b</li>\n<li>c</li>\n</ul>\n<pre><code>x\n</code></pre>");
});

test("blocks inside blocks", () => {
  const source = ["> # Title", "> ", "> 1. a", "> 2. b", "> ", "> ```js", "> f(1 < 2)", "> ```", "> ", "> | x |", "> |---|", "> | y |", "> > nested *quote*"].join("\n");
  const html = [
    "<blockquote>",
    "<h1>Title</h1>",
    "<ol>",
    "<li>a</li>",
    "<li>b</li>",
    "</ol>",
    '<pre><code class="language-js">f(1 &lt; 2)',
    "</code></pre>",
    "<table>",
    "<thead>",
    "<tr><th>x</th></tr>",
    "</thead>",
    "<tbody>",
    "<tr><td>y</td></tr>",
    "</tbody>",
    "</table>",
    "<blockquote>",
    "<p>nested <em>quote</em></p>",
    "</blockquote>",
    "</blockquote>",
  ].join("\n");
  assert.equal(render(source), html);
});

test("everything dangerous is escaped in every place", () => {
  const source = [
    '# <script>alert("x")</script>',
    "",
    '<img src=x onerror="a()"> & more',
    "",
    '- <b>item</b> "q"',
    "",
    "| <th> |",
    "|---|",
    "| <td> |",
    "",
    '> <i>quote</i> & "q"',
    "",
    '[<a>](http://x.y/?a=1&b="2")',
    "",
    "`<code>`",
  ].join("\n");
  const html = [
    "<h1>&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;</h1>",
    "<p>&lt;img src=x onerror=&quot;a()&quot;&gt; &amp; more</p>",
    "<ul>",
    "<li>&lt;b&gt;item&lt;/b&gt; &quot;q&quot;</li>",
    "</ul>",
    "<table>",
    "<thead>",
    "<tr><th>&lt;th&gt;</th></tr>",
    "</thead>",
    "<tbody>",
    "<tr><td>&lt;td&gt;</td></tr>",
    "</tbody>",
    "</table>",
    "<blockquote>",
    "<p>&lt;i&gt;quote&lt;/i&gt; &amp; &quot;q&quot;</p>",
    "</blockquote>",
    '<p><a href="http://x.y/?a=1&amp;b=&quot;2&quot;">&lt;a&gt;</a></p>',
    "<p><code>&lt;code&gt;</code></p>",
  ].join("\n");
  assert.equal(render(source), html);
});

test("a document of one thousand paragraphs renders quickly and in order", () => {
  const paragraphs = Array.from({ length: 1000 }, (_, index) => `Paragraph *${index}* with [a link](u${index}) and \`code\`.`);
  const html = paragraphs.map((_, index) => `<p>Paragraph <em>${index}</em> with <a href="u${index}">a link</a> and <code>code</code>.</p>`);
  const started = Date.now();
  assert.equal(render(paragraphs.join("\n\n")), html.join("\n"));
  assert.ok(Date.now() - started < 2000);
});

test("a long unclosed run of delimiters does not take forever", () => {
  const source = "*a ".repeat(2000);
  const started = Date.now();
  assert.equal(render(source), `<p>${"*a ".repeat(2000).trimEnd()}</p>`);
  assert.ok(Date.now() - started < 5000);
});
