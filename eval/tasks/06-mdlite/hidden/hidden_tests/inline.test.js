const test = require("node:test");
const assert = require("node:assert/strict");
const { render } = require("../src/index");

function p(html) {
  return `<p>${html}</p>`;
}

test("plain text is escaped", () => {
  assert.equal(render("a & b < c"), p("a &amp; b &lt; c"));
});

test("emphasis and strong with stars", () => {
  assert.equal(render("*a*"), p("<em>a</em>"));
  assert.equal(render("**a**"), p("<strong>a</strong>"));
  assert.equal(render("x*a*y"), p("x<em>a</em>y"));
  assert.equal(render("x**a**y"), p("x<strong>a</strong>y"));
  assert.equal(render("*a b c*"), p("<em>a b c</em>"));
});

test("emphasis and strong with underscores", () => {
  assert.equal(render("_a_"), p("<em>a</em>"));
  assert.equal(render("__a__"), p("<strong>a</strong>"));
  assert.equal(render("(_a_)"), p("(<em>a</em>)"));
  assert.equal(render("_a_."), p("<em>a</em>."));
});

test("underscores inside words are plain", () => {
  assert.equal(render("snake_case_name"), p("snake_case_name"));
  assert.equal(render("a_b_ c"), p("a_b_ c"));
  assert.equal(render("_a_b"), p("_a_b"));
  assert.equal(render("1_2_3"), p("1_2_3"));
  assert.equal(render("é_a_é"), p("é_a_é"));
  assert.equal(render("__init__.py"), p("<strong>init</strong>.py"));
  assert.equal(render("a__init__.py"), p("a__init__.py"));
});

test("a delimiter next to whitespace does not open or close", () => {
  assert.equal(render("2 * 3 * 4"), p("2 * 3 * 4"));
  assert.equal(render("a * b*"), p("a * b*"));
  assert.equal(render("*a *"), p("*a *"));
  assert.equal(render("* a*"), "<ul>\n<li>a*</li>\n</ul>");
  assert.equal(render("a _ b _ c"), p("a _ b _ c"));
  assert.equal(render("**a **"), p("**a **"));
  assert.equal(render("a ** b**"), p("a ** b**"));
});

test("the nearest closing run wins", () => {
  assert.equal(render("*a* *b*"), p("<em>a</em> <em>b</em>"));
  assert.equal(render("*a * b*"), p("<em>a * b</em>"));
  assert.equal(render("**a** **b**"), p("<strong>a</strong> <strong>b</strong>"));
});

test("a run needs a closing run of its own length", () => {
  assert.equal(render("*a**b*"), p("<em>a**b</em>"));
  assert.equal(render("**a*b**"), p("<strong>a*b</strong>"));
  assert.equal(render("*a **b** c*"), p("<em>a <strong>b</strong> c</em>"));
  assert.equal(render("**a *b* c**"), p("<strong>a <em>b</em> c</strong>"));
  assert.equal(render("*a"), p("*a"));
  assert.equal(render("a**"), p("a**"));
  assert.equal(render("**a*"), p("**a*"));
});

test("runs of three or more are plain text", () => {
  assert.equal(render("***a***"), p("***a***"));
  assert.equal(render("a ***b*** c"), p("a ***b*** c"));
  assert.equal(render("*a***b*"), p("<em>a***b</em>"));
});

test("different characters do not match each other", () => {
  assert.equal(render("*a_"), p("*a_"));
  assert.equal(render("_a *b* c_"), p("<em>a <em>b</em> c</em>"));
  assert.equal(render("*a _b_ c*"), p("<em>a <em>b</em> c</em>"));
  assert.equal(render("__a **b** c__"), p("<strong>a <strong>b</strong> c</strong>"));
});

test("strikethrough", () => {
  assert.equal(render("~~a~~"), p("<del>a</del>"));
  assert.equal(render("a ~~b c~~ d"), p("a <del>b c</del> d"));
  assert.equal(render("~a~"), p("~a~"));
  assert.equal(render("~~~a~~~"), p("~~~a~~~"));
  assert.equal(render("~~ a~~"), p("~~ a~~"));
  assert.equal(render("~~**a**~~"), p("<del><strong>a</strong></del>"));
  assert.equal(render("**~~a~~ b**"), p("<strong><del>a</del> b</strong>"));
});

test("emphasis does not cross paragraphs or list items", () => {
  assert.equal(render("*a\n\nb*"), p("*a") + "\n" + p("b*"));
  assert.equal(render("- *a\n- b*"), "<ul>\n<li>*a</li>\n<li>b*</li>\n</ul>");
});

test("emphasis may span a line break", () => {
  assert.equal(render("*a\nb*"), p("<em>a\nb</em>"));
});

test("code spans", () => {
  assert.equal(render("`a`"), p("<code>a</code>"));
  assert.equal(render("x `a < b` y"), p("x <code>a &lt; b</code> y"));
  assert.equal(render("``a`b``"), p("<code>a`b</code>"));
  assert.equal(render("` a `"), p("<code> a </code>"));
  assert.equal(render("```a```"), p("<code>a</code>"));
  assert.equal(render("``a`"), p("``a`"));
  assert.equal(render("`a``"), p("`a``"));
  assert.equal(render("`a``b` c"), p("<code>a``b</code> c"));
  assert.equal(render("`` `a` ``"), p("<code> `a` </code>"));
});

test("nothing inside a code span is interpreted", () => {
  assert.equal(render("`*a*`"), p("<code>*a*</code>"));
  assert.equal(render("`**a**` **b**"), p("<code>**a**</code> <strong>b</strong>"));
  assert.equal(render("`[a](b)`"), p("<code>[a](b)</code>"));
  assert.equal(render("`a\\*b`"), p("<code>a\\*b</code>"));
  assert.equal(render("`\\`"), p("<code>\\</code>"));
  assert.equal(render("*a `*` b*"), p("<em>a <code>*</code> b</em>"));
});

test("a code span takes its spaces and line break as they are", () => {
  assert.equal(render("`a\nb`"), p("<code>a\nb</code>"));
});

test("backslash escapes", () => {
  assert.equal(render("\\*a\\*"), p("*a*"));
  assert.equal(render("\\_a\\_ \\~ \\` \\\\ \\[ \\] \\( \\) \\! \\# \\| \\> \\<"), p("_a_ ~ ` \\ [ ] ( ) ! # | &gt; &lt;"));
  assert.equal(render("a\\b \\n \\& \\1"), p("a\\b \\n \\&amp; \\1"));
  assert.equal(render("a\\"), p("a\\"));
  assert.equal(render("\\\\*a*"), p("\\<em>a</em>"));
});

test("an escaped character is not part of a run", () => {
  assert.equal(render("**a\\***"), p("<strong>a*</strong>"));
  assert.equal(render("\\**a*"), p("*<em>a</em>"));
  assert.equal(render("*a\\*"), p("*a*"));
});

test("an escape stops a link or an image", () => {
  assert.equal(render("\\[a](b)"), p("[a](b)"));
  assert.equal(render("!\\[a](b)"), p("![a](b)"));
  assert.equal(render("\\![a](b)"), p('!<a href="b">a</a>'));
});

test("links", () => {
  assert.equal(render("[a](b)"), p('<a href="b">a</a>'));
  assert.equal(render("x [a b](http://x.y/z?p=1&q=2) y"), p('x <a href="http://x.y/z?p=1&amp;q=2">a b</a> y'));
  assert.equal(render('[a](b "t")'), p('<a href="b" title="t">a</a>'));
  assert.equal(render('[a](b   "two words"  )'), p('<a href="b" title="two words">a</a>'));
  assert.equal(render("[a](b )"), p('<a href="b">a</a>'));
  assert.equal(render('[a](b "t<&>")'), p('<a href="b" title="t&lt;&amp;&gt;">a</a>'));
  assert.equal(render('[a](b"c")'), p('<a href="b&quot;c&quot;">a</a>'));
});

test("link text is inline text", () => {
  assert.equal(render("[*a* `b` **c**](d)"), p('<a href="d"><em>a</em> <code>b</code> <strong>c</strong></a>'));
  assert.equal(render("[a & b](c)"), p('<a href="c">a &amp; b</a>'));
  assert.equal(render("*[a](b)*"), p('<em><a href="b">a</a></em>'));
});

test("emphasis cannot cross a link boundary", () => {
  assert.equal(render("*a [b*](c) d*"), p('<em>a <a href="c">b*</a> d</em>'));
  assert.equal(render("[*a](b)*"), p('<a href="b">*a</a>*'));
});

test("a url with delimiter characters is not emphasis", () => {
  assert.equal(render("*a [b](c_d_e) f*"), p('<em>a <a href="c_d_e">b</a> f</em>'));
  assert.equal(render("[a](http://x.y/*b*/c)"), p('<a href="http://x.y/*b*/c">a</a>'));
  assert.equal(render("[a](b__c) _d_"), p('<a href="b__c">a</a> <em>d</em>'));
});

test("brackets nest in link text, escaped and coded ones do not count", () => {
  assert.equal(render("[a [b] c](d)"), p('<a href="d">a [b] c</a>'));
  assert.equal(render("[a \\] b](c)"), p('<a href="c">a ] b</a>'));
  assert.equal(render("[a `]` b](c)"), p('<a href="c">a <code>]</code> b</a>'));
  assert.equal(render("[a](b)](c)"), p('<a href="b">a</a>](c)'));
});

test("what is not a link stays text", () => {
  assert.equal(render("[a]"), p("[a]"));
  assert.equal(render("[a] (b)"), p("[a] (b)"));
  assert.equal(render("[a]()"), p("[a]()"));
  assert.equal(render("[a](b c)"), p("[a](b c)"));
  assert.equal(render("[a](b"), p("[a](b"));
  assert.equal(render("[a](javascript:alert(1))"), p("[a](javascript:alert(1))"));
  assert.equal(render("[a](b(c))"), p("[a](b(c))"));
  assert.equal(render("[a (b)"), p("[a (b)"));
  assert.equal(render('[a](b "c)'), p('[a](b &quot;c)'));
  assert.equal(render("[[a](b)"), p('[<a href="b">a</a>'));
});

test("unsafe link schemes become a hash", () => {
  assert.equal(render("[a](javascript:x)"), p('<a href="#">a</a>'));
  assert.equal(render("[a](JavaScript:x)"), p('<a href="#">a</a>'));
  assert.equal(render("[a](VBSCRIPT:x)"), p('<a href="#">a</a>'));
  assert.equal(render("[a](data:text/html,x)"), p('<a href="#">a</a>'));
  assert.equal(render('[a](javascript:x "t")'), p('<a href="#" title="t">a</a>'));
  assert.equal(render("[a](https://javascript.info)"), p('<a href="https://javascript.info">a</a>'));
  assert.equal(render("[a](database:x)"), p('<a href="database:x">a</a>'));
  assert.equal(render("[a](./javascript:x)"), p('<a href="./javascript:x">a</a>'));
  assert.equal(render("![a](javascript:x)"), p('<img src="#" alt="a">'));
});

test("images", () => {
  assert.equal(render("![alt text](p.png)"), p('<img src="p.png" alt="alt text">'));
  assert.equal(render('![a](p.png "t")'), p('<img src="p.png" alt="a" title="t">'));
  assert.equal(render("![](p.png)"), p('<img src="p.png" alt="">'));
  assert.equal(render("x ![a](b) y"), p('x <img src="b" alt="a"> y'));
  assert.equal(render('![a & "b"](c&d)'), p('<img src="c&amp;d" alt="a &amp; &quot;b&quot;">'));
});

test("image alt text is plain", () => {
  assert.equal(render("![a *b* `c`](d)"), p('<img src="d" alt="a *b* `c`">'));
  assert.equal(render("![a\\*b](d)"), p('<img src="d" alt="a*b">'));
  assert.equal(render("![a\\x](d)"), p('<img src="d" alt="a\\x">'));
  assert.equal(render("![a [b] c](d)"), p('<img src="d" alt="a [b] c">'));
});

test("what is not an image", () => {
  assert.equal(render("![a]"), p("![a]"));
  assert.equal(render("a ! [b](c)"), p('a ! <a href="c">b</a>'));
  assert.equal(render("!!"), p("!!"));
  assert.equal(render("![a](b c)"), p("![a](b c)"));
});

test("an image inside a link", () => {
  assert.equal(render("[![a](i.png)](page)"), p('<a href="page"><img src="i.png" alt="a"></a>'));
});

test("autolinks", () => {
  assert.equal(render("<http://x.y/z>"), p('<a href="http://x.y/z">http://x.y/z</a>'));
  assert.equal(render("see <https://x.y/?a=1&b=2> now"), p('see <a href="https://x.y/?a=1&amp;b=2">https://x.y/?a=1&amp;b=2</a> now'));
  assert.equal(render("<http://x.y/*a*>"), p('<a href="http://x.y/*a*">http://x.y/*a*</a>'));
});

test("what is not an autolink", () => {
  assert.equal(render("<http://>"), p("&lt;http://&gt;"));
  assert.equal(render("<ftp://x.y>"), p("&lt;ftp://x.y&gt;"));
  assert.equal(render("<http://a b>"), p("&lt;http://a b&gt;"));
  assert.equal(render("<mailto:a@b.c>"), p("&lt;mailto:a@b.c&gt;"));
  assert.equal(render("<HTTP://x.y>"), p("&lt;HTTP://x.y&gt;"));
  assert.equal(render("http://x.y"), p("http://x.y"));
  assert.equal(render("a <b> c"), p("a &lt;b&gt; c"));
});

test("hard line breaks", () => {
  assert.equal(render("a  \nb"), p("a<br>\nb"));
  assert.equal(render("a     \nb"), p("a<br>\nb"));
  assert.equal(render("a \nb"), p("a\nb"));
  assert.equal(render("a\t\nb"), p("a\nb"));
  assert.equal(render("a  \nb  \nc  "), p("a<br>\nb<br>\nc"));
  assert.equal(render("a\\\nb"), p("a\\\nb"));
  assert.equal(render("*a*  \nb"), p("<em>a</em><br>\nb"));
  assert.equal(render("a  \n   b"), p("a<br>\nb"));
});

test("a long line of mixed inline text", () => {
  const source = "Use **`render`** to turn _text_ into [HTML](https://x.y/docs \"Docs\"), ~~never~~ ![logo](l.png) & <https://x.y>.";
  const html = 'Use <strong><code>render</code></strong> to turn <em>text</em> into <a href="https://x.y/docs" title="Docs">HTML</a>, <del>never</del> <img src="l.png" alt="logo"> &amp; <a href="https://x.y">https://x.y</a>.';
  assert.equal(render(source), p(html));
});
