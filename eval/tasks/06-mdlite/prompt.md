# mdlite: a small Markdown renderer

Implement `render(markdown)` in `src/index.js` (CommonJS, Node 20 or later, no dependencies). It takes a string and returns HTML as a string. `src/index.js` must export it as `module.exports = { render }`; the rest of `src/` is yours to organise. `src/index.js` is a stub and `node --test test/` runs three examples. The output must match the rules below character for character, because tests compare whole strings. Anything these rules do not cover is not tested.

## The whole document

- `\r\n` and `\r` count as `\n`.
- The HTML of the blocks is joined with a single `\n`, with no newline at the start or the end. A document with no block (empty, or only blank lines) gives `""`.
- A **blank line** is empty or has only spaces and tabs. Blank lines separate blocks and produce nothing.
- Spaces and tabs at the start of a line never matter for what kind of line it is, so there are no nested lists and no indented code. Only the lines inside fenced code are kept exactly as written.
- Raw HTML is never passed through. In any text, code, URL, title or alt text, `&`, `<`, `>` and `"` become `&amp;`, `&lt;`, `&gt;` and `&quot;`. Nothing else is escaped (`'` stays as it is).

## Blocks

At the start of a block, the first of these that fits the line decides what the block is: fenced code, heading, rule, quote, table, list, paragraph.

### Fenced code

A line that begins (after its indentation) with three or more backticks and has no other backtick on it opens a fence. The text after the backticks, trimmed, is the info string. The fence closes at the next line that has only backticks on it (spaces around them are allowed) and at least as many backticks as the opening line. A fence that is never closed runs to the end of the document (or to the end of the quote it is in). Every line between the two is kept exactly (no trimming), escaped, and followed by `\n`. The output is `<pre><code>`, those lines, `</code></pre>`. If the first word of the info string consists only of ASCII letters, digits, `_`, `+` and `-`, the tag is `<code class="language-WORD">`.

```
render("```js\nlet a = 1 < 2;\n```")  ->  '<pre><code class="language-js">let a = 1 &lt; 2;\n</code></pre>'
render("```\n```")                      ->  '<pre><code></code></pre>'
```

### Heading

One to six `#`, then one or more spaces or tabs and the text, or the end of the line. The text is trimmed and is inline text. The output is `<hN>`, the rendered text, `</hN>`. Seven or more `#`, or a `#` that is not followed by a space, tab or the end of the line, is not a heading. Closing `#` characters are not supported (they stay in the text), and neither are underlined headings: `Title` over `=====` is a paragraph, and `Title` over `---` is a paragraph followed by a rule.

### Rule

A line of three or more `-`, or three or more `*`, or three or more `_` (one kind of character only, nothing else on the line except spaces) gives `<hr>`.

### Quote

A line that begins (after its indentation) with `>`. Consecutive such lines form one quote. Remove the `>` and one following space from each; the remaining lines are the content, and they are parsed as a document of their own, so quotes nest and can hold any block. The output is `<blockquote>`, then the HTML of each block inside, then `</blockquote>`, joined with `\n`. A line without `>` ends the quote. A quote with no block inside gives `<blockquote>\n</blockquote>`.

```
render("> a\n> b\n>\n> - c")  ->  '<blockquote>\n<p>a\nb</p>\n<ul>\n<li>c</li>\n</ul>\n</blockquote>'
```

### Table

A table starts at a line that contains a `|`, when the next line is a delimiter row with the same number of cells. Otherwise those lines are not a table.

- To get the cells of a row: trim the line, drop one `|` from its start and one from its end (the end one only if it is not preceded by a backslash), split it at every `|` that is not preceded by a backslash, replace each `\|` with `|`, and trim every cell. This happens before inline parsing, also inside code spans.
- A delimiter row is a line that contains a `|` and whose cells are each one or more `-` with an optional `:` before and an optional `:` after. A colon before only means left alignment, after only means right, both mean center, none means no alignment.
- The body rows are the following lines, up to the first blank line or the first line with no `|` in it. A body row with more cells than the header loses the extra ones; one with fewer gets empty cells.
- The cells are inline text. A cell with an alignment has `style="text-align:ALIGN"` with ALIGN `left`, `right` or `center`, written right after the tag name: `<th style="text-align:left">`.
- The output is these lines joined with `\n`: `<table>`, `<thead>`, the header row as `<tr>` with `<th>` cells and `</tr>` on one line, `</thead>`, then `<tbody>`, each body row as one line `<tr><td>…</td>…</tr>`, `</tbody>` (these three parts are left out when there is no body row), `</table>`.

```
render("| a | b |\n|:--|--:|\n| 1 |")
->  '<table>\n<thead>\n<tr><th style="text-align:left">a</th><th style="text-align:right">b</th></tr>\n</thead>\n<tbody>\n<tr><td style="text-align:left">1</td><td style="text-align:right"></td></tr>\n</tbody>\n</table>'
```

### List

A line that (after its indentation) starts with `-`, `*` or `+`, or with one to nine digits and a `.`, followed by one or more spaces or tabs and at least one more character, is a list item. Consecutive item lines of the same sort (bullet or number) form one list; the bullet characters `-`, `*` and `+` may be mixed in one list. Changing from bullets to numbers, or back, starts a new list. A blank line ends the list.

- A line that is not blank, starts no block of the kinds above, and follows an item line, belongs to that item: its text (trimmed) is added after a `\n`.
- Bullets give `<ul>`. Numbers give `<ol>`, or `<ol start="N">` when the number of the first item is not 1 (`N` written as a plain integer: `007.` gives `7`); the other numbers are ignored.
- The output is the opening tag, one `<li>` + inline text + `</li>` per item, the closing tag, all joined with `\n`.

```
render("3. a\n   more\n4. b")  ->  '<ol start="3">\n<li>a\nmore</li>\n<li>b</li>\n</ol>'
```

### Paragraph

Everything else. A paragraph takes lines until a blank line, or a line that starts a fenced code block, heading, rule, quote, table or list item. Its text is the lines without their leading whitespace, joined with `\n`, without trailing whitespace; the output is `<p>`, the rendered text, `</p>`.

## Inline text

Headings, paragraphs, list items and table cells hold inline text. It is read from left to right, and at each position the first of these rules that fits is used. Text that none of them takes is plain text, which is escaped as above.

1. **Backslash escape.** `\` followed by one of ``\ ` * _ ~ [ ] ( ) ! # < > |`` gives that character as plain text. Any other `\` is a plain backslash.
2. **Code span.** A run of N backticks, followed later by the nearest run of exactly N backticks (runs of other lengths in between are skipped), gives `<code>`, the characters between the two runs unchanged (only escaped), `</code>`. Without such a closing run, the backticks are plain text. Nothing inside a code span is interpreted, and a backslash in it is just a backslash.
3. **Image.** `![alt](url)` or `![alt](url "title")` gives `<img src="url" alt="alt">`, with ` title="title"` added after the alt attribute when there is a title. The alt text is the text between the brackets with backslash escapes resolved and no other markup interpreted.
4. **Link.** `[text](url)` or `[text](url "title")` gives `<a href="url">text</a>`, with ` title="title"` added after the href attribute when there is a title. The text is inline text of its own.
5. **Autolink.** `<http://…>` or `<https://…>` with one or more characters that are not whitespace, `<` or `>` before the closing `>` gives `<a href="URL">URL</a>`. Any other `<` is plain text.
6. **Emphasis**, below.

For images and links: the text between the brackets ends at the matching `]`. Brackets nest, but an escaped bracket or one inside a code span does not count. That `]` must be followed at once by `(`. The url is one or more characters, none of them whitespace or a parenthesis. The optional title is whitespace, `"`, characters that are not `"`, `"`; spaces may come before the `)`. Url and title are used as written (no escapes are resolved), only HTML-escaped. If all of this does not fit, the `[` (or `![`) is plain text and reading goes on right after it. A url that starts, in any letter case, with `javascript:`, `vbscript:` or `data:` is replaced by `#` (`href="#"`, `src="#"`). An image can sit inside link text: `[![a](i.png)](page)` is a link around an image.

```
render("[a *b*](http://x.y/?p=1&q=2 \"T\")")
->  '<p><a href="http://x.y/?p=1&amp;q=2" title="T">a <em>b</em></a></p>'
render("[a](javascript:alert(1))")   ->  '<p>[a](javascript:alert(1))</p>'
render("[a](JavaScript:x)")          ->  '<p><a href="#">a</a></p>'
render("![a\\*b](p.png)")            ->  '<p><img src="p.png" alt="a*b"></p>'
```

(The second example is plain text because the url contains parentheses.)

### Emphasis

A **run** is a maximal sequence of one repeated character, `*`, `_` or `~`, at the place being read. A run of `*` or `_` of length 1 means emphasis (`<em>`), of length 2 strong (`<strong>`); a run of `~` of length 2 means strikethrough (`<del>`). Every other run (a single `~`, any run of three or more) is plain text.

- A run **can open** when the character right after it exists and is not whitespace and, for `_`, the character right before it is not a letter or digit (or does not exist).
- A run **can close** when the character right before it is not whitespace and, for `_`, the character right after it is not a letter or digit (or does not exist).
- "Letter or digit" means any Unicode letter or number. "Before" and "after" look at the source text, whatever the neighbours turn out to be.
- A run that can open takes the nearest later run with the same character and the same length that can close. Everything between them is rendered as inline text of its own (so emphasis nests) and goes between the tags. A run that finds no closing run is plain text. A run that has been used as a closing run is used up.
- Characters taken by rules 1 to 5 (escapes, code spans, images, links, autolinks) are not part of any run, and emphasis cannot reach into link text or out of it.

```
render("**a *b* c** _d_ snake_case_x ~~z~~")
->  '<p><strong>a <em>b</em> c</strong> <em>d</em> snake_case_x <del>z</del></p>'
render("2 * 3 * 4")  ->  '<p>2 * 3 * 4</p>'
render("*a* *b*")    ->  '<p><em>a</em> <em>b</em></p>'
```

### Line breaks inside text

Inline text of a paragraph or list item can hold `\n`. Spaces and tabs just before a `\n` are removed; if there were two or more spaces, `<br>` takes their place. `"a  \nb"` gives `<p>a<br>\nb</p>` and `"a \nb"` gives `<p>a\nb</p>`.
