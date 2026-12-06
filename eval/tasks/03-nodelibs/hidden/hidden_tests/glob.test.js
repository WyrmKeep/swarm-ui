const test = require("node:test");
const assert = require("node:assert/strict");
const { match } = require("../src/glob");

function check(pattern, yes, no) {
  for (const path of yes) assert.equal(match(pattern, path), true, `${pattern} should match ${path}`);
  for (const path of no) assert.equal(match(pattern, path), false, `${pattern} should not match ${path}`);
}

test("literal text matches itself only", () => {
  check("a/b.txt", ["a/b.txt"], ["a/b_txt", "a/b.txt/", "x/a/b.txt", "a/b.tx"]);
});

test("star stays inside a segment", () => {
  check("*.js", ["a.js", ".js", "x.test.js"], ["a/b.js", "a.jsx", "a.ts"]);
  check("src/*/index.js", ["src/a/index.js"], ["src/index.js", "src/a/b/index.js"]);
  check("a*b", ["ab", "axxb", "a.b"], ["a/b", "axxc"]);
});

test("star matches a leading dot", () => {
  check("*", [".hidden", "visible"], ["a/b"]);
});

test("question mark is exactly one character that is not a slash", () => {
  check("a?c", ["abc", "a.c"], ["ac", "abbc", "a/c"]);
  check("???", ["abc"], ["ab", "abcd"]);
});

test("character classes and ranges", () => {
  check("file[0-9].txt", ["file3.txt"], ["file.txt", "filea.txt", "file33.txt"]);
  check("[abc]x", ["ax", "cx"], ["dx", "abx"]);
  check("[a-cx-z]", ["b", "y"], ["d", "m"]);
});

test("negated classes use ! or ^ and never match a slash", () => {
  check("[!a]b", ["xb", "1b"], ["ab", "/b"]);
  check("[^a]b", ["xb"], ["ab"]);
  check("a[!x]b", ["a1b"], ["a/b", "axb"]);
});

test("a closing bracket first in a class is a member", () => {
  check("[]a]", ["]", "a"], ["b"]);
  check("[!]a]", ["b"], ["]", "a"]);
});

test("an unterminated bracket or brace is literal", () => {
  check("a[b", ["a[b"], ["ab"]);
  check("a{b", ["a{b"], ["ab"]);
  check("{a,b", ["{a,b"], ["a", "b"]);
});

test("braces give alternatives", () => {
  check("*.{js,ts}", ["a.js", "b.ts"], ["a.css", "a.jsx"]);
  check("{a,bc}d", ["ad", "bcd"], ["bd", "d"]);
  check("x{,y}z", ["xz", "xyz"], ["xyyz"]);
  check("{src,test}/**/*.js", ["src/a.js", "test/x/y.js"], ["lib/a.js"]);
});

test("alternatives may contain wildcards and classes", () => {
  check("{a*,[bc]?}", ["abc", "bx", "cz"], ["dx", "bxx"]);
});

test("a comma outside braces is just a comma", () => {
  check("a,b", ["a,b"], ["a", "b"]);
});

test("backslash makes the next character literal", () => {
  check("a\\*b", ["a*b"], ["axb", "ab"]);
  check("a\\?", ["a?"], ["ab"]);
  check("\\[x]", ["[x]"], ["x"]);
  check("a\\{b,c}", ["a{b,c}"], ["ab", "ac"]);
  check("a\\\\b", ["a\\b"], ["ab"]);
  check("ab\\", ["ab\\"], ["ab"]);
});

test("globstar in the middle matches zero or more segments", () => {
  check("a/**/b", ["a/b", "a/x/b", "a/x/y/b"], ["a/xb", "ab", "x/a/b", "a/b/c"]);
});

test("globstar at the start matches zero or more segments", () => {
  check("**/b", ["b", "x/b", "x/y/b"], ["xb", "b/c", "x/yb"]);
  check("**/*.js", ["a.js", "src/a.js", "src/lib/a.js"], ["a.ts", "src/a.ts"]);
});

test("globstar at the end needs at least one segment below", () => {
  check("a/**", ["a/x", "a/x/y", "a/.hidden/z"], ["a", "b/x", "ab/x"]);
});

test("a lone globstar matches every path", () => {
  check("**", ["", "a", "a/b", "a/b/c.txt"], []);
});

test("double stars that are not a whole segment act like one star", () => {
  check("a**b", ["axb", "ab", "axxb"], ["a/b", "ax/xb"]);
  check("**x", ["x", "ax"], ["a/x", "a/bx"]);
  check("x**", ["x", "xa"], ["x/a"]);
});

test("patterns match the whole path, case-sensitively", () => {
  check("README.md", ["README.md"], ["readme.md", "docs/README.md", "README.md.bak"]);
});

test("regular expression characters in the pattern are literal", () => {
  check("a.b+c(d)|e^$", ["a.b+c(d)|e^$"], ["axb+c(d)|e^$"]);
});

test("mixed example", () => {
  check("src/**/test-[0-9]?.{js,mjs}", ["src/test-1a.js", "src/x/y/test-92.mjs"], ["src/test-a1.js", "src/test-1a.ts", "lib/test-1a.js"]);
});
