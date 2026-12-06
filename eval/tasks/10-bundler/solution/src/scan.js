const IDENTIFIER = /[A-Za-z0-9_$]/;
const WHITESPACE = /\s/;
const QUOTES = ["'", '"'];
const KEYWORD = "require";

class DynamicRequire extends Error {}

function skipLineComment(source, index) {
  const end = source.indexOf("\n", index);
  return end === -1 ? source.length : end + 1;
}

function skipBlockComment(source, index) {
  const end = source.indexOf("*/", index + 2);
  return end === -1 ? source.length : end + 2;
}

function skipString(source, index) {
  const quote = source[index];
  let position = index + 1;
  while (position < source.length && source[position] !== quote) {
    position += source[position] === "\\" ? 2 : 1;
  }
  return position + 1;
}

function skipSpace(source, index) {
  let position = index;
  while (position < source.length && WHITESPACE.test(source[position])) position++;
  return position;
}

function readCall(source, start) {
  let position = skipSpace(source, start + KEYWORD.length);
  if (source[position] !== "(") return null;
  position = skipSpace(source, position + 1);
  const quote = source[position];
  if (!QUOTES.includes(quote)) throw new DynamicRequire();
  const end = skipString(source, position);
  const request = source.slice(position + 1, end - 1);
  const close = skipSpace(source, end);
  if (source[close] !== ")") throw new DynamicRequire();
  return { request, next: close + 1 };
}

function findRequires(source) {
  const requests = [];
  let index = 0;
  while (index < source.length) {
    const character = source[index];
    const following = source[index + 1];
    if (character === "/" && following === "/") {
      index = skipLineComment(source, index);
    } else if (character === "/" && following === "*") {
      index = skipBlockComment(source, index);
    } else if (QUOTES.includes(character) || character === "`") {
      index = skipString(source, index);
    } else if (source.startsWith(KEYWORD, index) && !IDENTIFIER.test(source[index - 1] ?? " ") && source[index - 1] !== ".") {
      const call = IDENTIFIER.test(source[index + KEYWORD.length] ?? " ") ? null : readCall(source, index);
      if (call) {
        requests.push(call.request);
        index = call.next;
      } else {
        index += KEYWORD.length;
      }
    } else {
      index++;
    }
  }
  return requests;
}

module.exports = { findRequires, DynamicRequire };
