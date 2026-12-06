const test = require("node:test");
const assert = require("node:assert/strict");
const { render } = require("../src/index");

test("an empty or blank document has no blocks", () => {
  assert.equal(render(""), "");
  assert.equal(render("\n\n  \n\t\n"), "");
});

test("line endings of all kinds are the same", () => {
  assert.equal(render("a\r\nb\r\n\r\nc\rd"), "<p>a\nb</p>\n<p>c\nd</p>");
});

test("blocks are joined with one newline and the output does not end with one", () => {
  assert.equal(render("# a\n\n\n\nb\n\n\n"), "<h1>a</h1>\n<p>b</p>");
});

test("headings of every level", () => {
  for (let level = 1; level <= 6; level++) {
    const marks = "#".repeat(level);
    assert.equal(render(`${marks} Title`), `<h${level}>Title</h${level}>`);
  }
});

test("heading text is trimmed and inline", () => {
  assert.equal(render("##   Hello  *you*   "), "<h2>Hello  <em>you</em></h2>");
  assert.equal(render("#\tTabbed"), "<h1>Tabbed</h1>");
  assert.equal(render("   ### indented"), "<h3>indented</h3>");
});

test("an empty heading", () => {
  assert.equal(render("#"), "<h1></h1>");
  assert.equal(render("###  "), "<h3></h3>");
});

test("things that are not headings", () => {
  assert.equal(render("#hashtag"), "<p>#hashtag</p>");
  assert.equal(render("####### seven"), "<p>####### seven</p>");
  assert.equal(render("#\\# x"), "<p>## x</p>");
});

test("closing hashes stay in the text", () => {
  assert.equal(render("## Title ##"), "<h2>Title ##</h2>");
});

test("underlines do not make headings", () => {
  assert.equal(render("Title\n====="), "<p>Title\n=====</p>");
  assert.equal(render("Title\n---"), "<p>Title</p>\n<hr>");
});

test("a heading interrupts a paragraph", () => {
  assert.equal(render("a\n# b\nc"), "<p>a</p>\n<h1>b</h1>\n<p>c</p>");
});

test("rules", () => {
  assert.equal(render("---"), "<hr>");
  assert.equal(render("***"), "<hr>");
  assert.equal(render("___"), "<hr>");
  assert.equal(render("-----   "), "<hr>");
  assert.equal(render("  ******"), "<hr>");
  assert.equal(render("a\n___\nb"), "<p>a</p>\n<hr>\n<p>b</p>");
});

test("things that are not rules", () => {
  assert.equal(render("--"), "<p>--</p>");
  assert.equal(render("-*-"), "<p>-*-</p>");
  assert.equal(render("---x"), "<p>---x</p>");
});

test("paragraphs keep their line breaks and lose indentation", () => {
  assert.equal(render("one\n   two\n\tthree  "), "<p>one\ntwo\nthree</p>");
});

test("blank lines split paragraphs", () => {
  assert.equal(render("a\n\nb\n  \nc"), "<p>a</p>\n<p>b</p>\n<p>c</p>");
});

test("text in angle brackets and ampersands is escaped", () => {
  assert.equal(render('a < b & c > d "e" \'f\''), "<p>a &lt; b &amp; c &gt; d &quot;e&quot; 'f'</p>");
  assert.equal(render("<div>raw</div>"), "<p>&lt;div&gt;raw&lt;/div&gt;</p>");
  assert.equal(render("&amp;"), "<p>&amp;amp;</p>");
});

test("fenced code", () => {
  assert.equal(render("```\nx\n```"), "<pre><code>x\n</code></pre>");
  assert.equal(render("```\n```"), "<pre><code></code></pre>");
  assert.equal(render("```js\nlet a = 1 < 2;\n```"), '<pre><code class="language-js">let a = 1 &lt; 2;\n</code></pre>');
});

test("fenced code keeps every line exactly", () => {
  assert.equal(render("```\n  indented\n\n# not a heading\n- not a list  \n\ttab\n```"), "<pre><code>  indented\n\n# not a heading\n- not a list  \n\ttab\n</code></pre>");
});

test("the info string only gives a class when its first word is plain", () => {
  assert.equal(render("```c++ extra words\nx\n```"), '<pre><code class="language-c++">x\n</code></pre>');
  assert.equal(render("```  python  \nx\n```"), '<pre><code class="language-python">x\n</code></pre>');
  assert.equal(render("```a.b\nx\n```"), "<pre><code>x\n</code></pre>");
  assert.equal(render("```{x}\nx\n```"), "<pre><code>x\n</code></pre>");
  assert.equal(render("```a_b-C9+\nx\n```"), '<pre><code class="language-a_b-C9+">x\n</code></pre>');
});

test("an unclosed fence runs to the end", () => {
  assert.equal(render("```\na\n\nb"), "<pre><code>a\n\nb\n</code></pre>");
});

test("a longer opening fence needs an equally long closing line", () => {
  assert.equal(render("````\n```\nx\n````"), "<pre><code>```\nx\n</code></pre>");
  assert.equal(render("```\nx\n````"), "<pre><code>x\n</code></pre>");
  assert.equal(render("````\nx\n```\n"), "<pre><code>x\n```\n\n</code></pre>");
});

test("a fence line with a backtick later on is not a fence", () => {
  assert.equal(render("```a`b"), "<p>```a`b</p>");
});

test("the closing fence may have spaces around it and the code is followed by more blocks", () => {
  assert.equal(render("```\nx\n   ```   \nafter"), "<pre><code>x\n</code></pre>\n<p>after</p>");
});

test("a fence interrupts a paragraph", () => {
  assert.equal(render("a\n```\nb\n```\nc"), "<p>a</p>\n<pre><code>b\n</code></pre>\n<p>c</p>");
});

test("quotes", () => {
  assert.equal(render("> a"), "<blockquote>\n<p>a</p>\n</blockquote>");
  assert.equal(render(">a\n>b"), "<blockquote>\n<p>a\nb</p>\n</blockquote>");
  assert.equal(render("> a\n\n> b"), "<blockquote>\n<p>a</p>\n</blockquote>\n<blockquote>\n<p>b</p>\n</blockquote>");
});

test("a quote can hold blocks and blank quote lines split paragraphs", () => {
  assert.equal(render("> a\n> b\n>\n> - c"), "<blockquote>\n<p>a\nb</p>\n<ul>\n<li>c</li>\n</ul>\n</blockquote>");
  assert.equal(render("> # h\n> text"), "<blockquote>\n<h1>h</h1>\n<p>text</p>\n</blockquote>");
});

test("quotes nest", () => {
  assert.equal(render("> a\n> > b\n> c"), "<blockquote>\n<p>a</p>\n<blockquote>\n<p>b</p>\n</blockquote>\n<p>c</p>\n</blockquote>");
  assert.equal(render(">> a"), "<blockquote>\n<blockquote>\n<p>a</p>\n</blockquote>\n</blockquote>");
});

test("only one space after the marker is removed", () => {
  assert.equal(render(">    - x"), "<blockquote>\n<ul>\n<li>x</li>\n</ul>\n</blockquote>");
  assert.equal(render(">     ```\n>     x"), "<blockquote>\n<pre><code>    x\n</code></pre>\n</blockquote>");
});

test("a quote with nothing inside", () => {
  assert.equal(render(">"), "<blockquote>\n</blockquote>");
  assert.equal(render("> \n>"), "<blockquote>\n</blockquote>");
});

test("a fence inside a quote ends with the quote", () => {
  assert.equal(render("> ```\n> x\ny"), "<blockquote>\n<pre><code>x\n</code></pre>\n</blockquote>\n<p>y</p>");
});

test("a quote interrupts a paragraph and a line without the marker ends the quote", () => {
  assert.equal(render("a\n> b\nc"), "<p>a</p>\n<blockquote>\n<p>b</p>\n</blockquote>\n<p>c</p>");
});

test("bullet lists", () => {
  assert.equal(render("- a\n- b"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>");
  assert.equal(render("* a\n+ b\n- c"), "<ul>\n<li>a</li>\n<li>b</li>\n<li>c</li>\n</ul>");
  assert.equal(render("-\ta\n-   b  "), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>");
});

test("numbered lists", () => {
  assert.equal(render("1. a\n2. b"), "<ol>\n<li>a</li>\n<li>b</li>\n</ol>");
  assert.equal(render("1. a\n1. b\n7. c"), "<ol>\n<li>a</li>\n<li>b</li>\n<li>c</li>\n</ol>");
  assert.equal(render("3. a\n4. b"), '<ol start="3">\n<li>a</li>\n<li>b</li>\n</ol>');
  assert.equal(render("007. a"), '<ol start="7">\n<li>a</li>\n</ol>');
  assert.equal(render("0. a"), '<ol start="0">\n<li>a</li>\n</ol>');
  assert.equal(render("123456789. a"), '<ol start="123456789">\n<li>a</li>\n</ol>');
});

test("a change of sort starts a new list and a blank line ends one", () => {
  assert.equal(render("- a\n1. b\n- c"), "<ul>\n<li>a</li>\n</ul>\n<ol>\n<li>b</li>\n</ol>\n<ul>\n<li>c</li>\n</ul>");
  assert.equal(render("- a\n\n- b"), "<ul>\n<li>a</li>\n</ul>\n<ul>\n<li>b</li>\n</ul>");
});

test("indentation does not nest lists", () => {
  assert.equal(render("- a\n  - b\n    - c"), "<ul>\n<li>a</li>\n<li>b</li>\n<li>c</li>\n</ul>");
});

test("continuation lines belong to the item", () => {
  assert.equal(render("3. a\n   more\n4. b"), '<ol start="3">\n<li>a\nmore</li>\n<li>b</li>\n</ol>');
  assert.equal(render("- a  \n  b\n  c"), "<ul>\n<li>a<br>\nb\nc</li>\n</ul>");
});

test("a block start ends the item", () => {
  assert.equal(render("- a\n# h"), "<ul>\n<li>a</li>\n</ul>\n<h1>h</h1>");
  assert.equal(render("- a\n---"), "<ul>\n<li>a</li>\n</ul>\n<hr>");
  assert.equal(render("- a\n> q"), "<ul>\n<li>a</li>\n</ul>\n<blockquote>\n<p>q</p>\n</blockquote>");
  assert.equal(render("- a\n```\nx\n```"), "<ul>\n<li>a</li>\n</ul>\n<pre><code>x\n</code></pre>");
});

test("a list interrupts a paragraph", () => {
  assert.equal(render("a\n- b\nc"), "<p>a</p>\n<ul>\n<li>b\nc</li>\n</ul>");
  assert.equal(render("a\n2. b"), '<p>a</p>\n<ol start="2">\n<li>b</li>\n</ol>');
});

test("markers without text or without a space are not items", () => {
  assert.equal(render("-"), "<p>-</p>");
  assert.equal(render("-a"), "<p>-a</p>");
  assert.equal(render("1.a"), "<p>1.a</p>");
  assert.equal(render("1) a"), "<p>1) a</p>");
  assert.equal(render("1234567890. a"), "<p>1234567890. a</p>");
  assert.equal(render("*a*"), "<p><em>a</em></p>");
  assert.equal(render("- \n- a"), "<p>-</p>\n<ul>\n<li>a</li>\n</ul>");
});

test("list items are inline text", () => {
  assert.equal(render("- **a** and `b`\n- [c](d)"), '<ul>\n<li><strong>a</strong> and <code>b</code></li>\n<li><a href="d">c</a></li>\n</ul>');
});

test("a block that fits several kinds takes the first", () => {
  assert.equal(render("- - -"), "<ul>\n<li>- -</li>\n</ul>");
  assert.equal(render("* * *"), "<ul>\n<li>* *</li>\n</ul>");
});
