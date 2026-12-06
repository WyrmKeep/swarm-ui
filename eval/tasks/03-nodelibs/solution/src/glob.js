const SEGMENT = "[^/]";
const GLOBSTAR_INNER = "(?:[^/]+/)*";
const GLOBSTAR_TAIL = "[^/]+(?:/[^/]+)*";
const REGEX_SPECIAL = /[.*+?^${}()|[\]\\/]/g;

function escape(char) {
  return char.replace(REGEX_SPECIAL, "\\$&");
}

function findClass(pattern, start) {
  let index = start + 1;
  let negated = false;
  if (pattern[index] === "!" || pattern[index] === "^") {
    negated = true;
    index += 1;
  }
  const from = index;
  if (pattern[index] === "]") index += 1;
  const end = pattern.indexOf("]", index);
  if (end === -1) return null;
  return { negated, members: pattern.slice(from, end), end };
}

function classRegex({ negated, members }) {
  const body = members.replace(/[\\\]^[]/g, "\\$&");
  return `(?!/)[${negated ? "^" : ""}${body}]`;
}

function findBrace(pattern, start) {
  for (let index = start + 1; index < pattern.length; index += 1) {
    if (pattern[index] === "\\") index += 1;
    else if (pattern[index] === "}") return index;
  }
  return -1;
}

function splitAlternatives(text) {
  const parts = [];
  let current = "";
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] === "\\" && index + 1 < text.length) {
      current += text[index] + text[index + 1];
      index += 1;
    } else if (text[index] === ",") {
      parts.push(current);
      current = "";
    } else {
      current += text[index];
    }
  }
  parts.push(current);
  return parts;
}

function isGlobstar(pattern, index, topLevel) {
  if (!topLevel || pattern.slice(index, index + 2) !== "**" || pattern[index + 2] === "*") return false;
  const before = index === 0 || pattern[index - 1] === "/";
  const after = index + 2 === pattern.length || pattern[index + 2] === "/";
  return before && after;
}

function translate(pattern, topLevel) {
  let out = "";
  let index = 0;
  while (index < pattern.length) {
    const char = pattern[index];
    if (char === "\\") {
      out += index + 1 < pattern.length ? escape(pattern[index + 1]) : "\\\\";
      index += 2;
    } else if (char === "*") {
      if (isGlobstar(pattern, index, topLevel)) {
        if (index + 2 === pattern.length) {
          out += index === 0 ? ".*" : GLOBSTAR_TAIL;
          index += 2;
        } else {
          out += GLOBSTAR_INNER;
          index += 3;
        }
      } else {
        while (pattern[index] === "*") index += 1;
        out += `${SEGMENT}*`;
      }
    } else if (char === "?") {
      out += SEGMENT;
      index += 1;
    } else if (char === "[") {
      const found = findClass(pattern, index);
      if (found === null) {
        out += escape(char);
        index += 1;
      } else {
        out += classRegex(found);
        index = found.end + 1;
      }
    } else if (char === "{") {
      const end = findBrace(pattern, index);
      if (end === -1) {
        out += escape(char);
        index += 1;
      } else {
        const alternatives = splitAlternatives(pattern.slice(index + 1, end));
        out += `(?:${alternatives.map((one) => translate(one, false)).join("|")})`;
        index = end + 1;
      }
    } else {
      out += escape(char);
      index += 1;
    }
  }
  return out;
}

function match(pattern, path) {
  return new RegExp(`^${translate(pattern, true)}$`, "s").test(path);
}

module.exports = { match };
