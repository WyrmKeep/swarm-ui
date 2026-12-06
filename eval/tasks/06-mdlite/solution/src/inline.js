const { escapeHtml } = require("./escape");

const ESCAPABLE = "\\`*_~[]()!#<>|";
const AUTOLINK = /^<(https?:\/\/[^\s<>]+)>/;
const DESTINATION = /^\(([^\s()]+)(?:\s+"([^"]*)")?\s*\)/;
const UNSAFE_SCHEME = /^(?:javascript|vbscript|data):/i;
const UNSAFE_REPLACEMENT = "#";
const WORD_CHARACTER = /[\p{L}\p{N}]/u;
const WHITESPACE = /\s/;
const HARD_BREAK = / {2,}\n/g;
const LINE_END_SPACE = /[ \t]+\n/g;
const DELIMITERS = "*_~";
const EMPHASIS_TAGS = {
  "*": { 1: "em", 2: "strong" },
  _: { 1: "em", 2: "strong" },
  "~": { 2: "del" },
};

function isWordCharacter(character) {
  return character !== undefined && WORD_CHARACTER.test(character);
}

function isSpace(character) {
  return character === undefined || WHITESPACE.test(character);
}

function runLength(text, start, character) {
  let end = start;
  while (text[end] === character) end++;
  return end - start;
}

function skipCodeSpan(text, start) {
  const length = runLength(text, start, "`");
  let position = start + length;
  while (position < text.length) {
    if (text[position] !== "`") {
      position++;
      continue;
    }
    const closing = runLength(text, position, "`");
    if (closing === length) return { end: position, next: position + closing, length };
    position += closing;
  }
  return null;
}

function findClosingBracket(text, open) {
  let depth = 0;
  let position = open;
  while (position < text.length) {
    const character = text[position];
    if (character === "\\") {
      position += 2;
    } else if (character === "`") {
      const span = skipCodeSpan(text, position);
      position = span ? span.next : position + runLength(text, position, "`");
    } else {
      if (character === "[") depth++;
      if (character === "]") depth--;
      if (depth === 0) return position;
      position++;
    }
  }
  return -1;
}

function parseBracketed(text, open) {
  const close = findClosingBracket(text, open);
  if (close < 0 || text[close + 1] !== "(") return null;
  const found = DESTINATION.exec(text.slice(close + 1));
  if (!found) return null;
  const url = UNSAFE_SCHEME.test(found[1]) ? UNSAFE_REPLACEMENT : found[1];
  return {
    inner: text.slice(open + 1, close),
    url,
    title: found[2],
    next: close + 1 + found[0].length,
  };
}

function unescapeText(text) {
  let result = "";
  for (let position = 0; position < text.length; position++) {
    const character = text[position];
    if (character === "\\" && ESCAPABLE.includes(text[position + 1] ?? "\0")) {
      result += text[position + 1];
      position++;
    } else {
      result += character;
    }
  }
  return result;
}

function titleAttribute(title) {
  return title === undefined ? "" : ` title="${escapeHtml(title)}"`;
}

function tokenize(text) {
  const tokens = [];
  let plain = "";
  const flush = () => {
    if (plain) tokens.push({ type: "text", text: plain });
    plain = "";
  };
  const push = (token) => {
    flush();
    tokens.push(token);
  };
  let position = 0;
  while (position < text.length) {
    const character = text[position];
    if (character === "\\" && ESCAPABLE.includes(text[position + 1] ?? "\0")) {
      push({ type: "html", html: escapeHtml(text[position + 1]) });
      position += 2;
    } else if (character === "`") {
      const span = skipCodeSpan(text, position);
      if (span) {
        const content = text.slice(position + span.length, span.end);
        push({ type: "html", html: `<code>${escapeHtml(content)}</code>` });
        position = span.next;
      } else {
        const length = runLength(text, position, "`");
        plain += "`".repeat(length);
        position += length;
      }
    } else if (character === "!" && text[position + 1] === "[") {
      const image = parseBracketed(text, position + 1);
      if (image) {
        const alt = escapeHtml(unescapeText(image.inner));
        push({ type: "html", html: `<img src="${escapeHtml(image.url)}" alt="${alt}"${titleAttribute(image.title)}>` });
        position = image.next;
      } else {
        plain += character;
        position++;
      }
    } else if (character === "[") {
      const link = parseBracketed(text, position);
      if (link) {
        const html = `<a href="${escapeHtml(link.url)}"${titleAttribute(link.title)}>${renderInline(link.inner)}</a>`;
        push({ type: "html", html });
        position = link.next;
      } else {
        plain += character;
        position++;
      }
    } else if (character === "<") {
      const auto = AUTOLINK.exec(text.slice(position));
      if (auto) {
        push({ type: "html", html: `<a href="${escapeHtml(auto[1])}">${escapeHtml(auto[1])}</a>` });
        position += auto[0].length;
      } else {
        plain += character;
        position++;
      }
    } else if (DELIMITERS.includes(character)) {
      const length = runLength(text, position, character);
      push({ type: "run", character, length, before: text[position - 1], after: text[position + length] });
      position += length;
    } else {
      plain += character;
      position++;
    }
  }
  flush();
  return tokens;
}

function canOpen(token) {
  if (!EMPHASIS_TAGS[token.character][token.length]) return false;
  if (isSpace(token.after)) return false;
  return token.character !== "_" || !isWordCharacter(token.before);
}

function canClose(token, opener) {
  if (token.type !== "run" || token.character !== opener.character || token.length !== opener.length) return false;
  if (isSpace(token.before)) return false;
  return token.character !== "_" || !isWordCharacter(token.after);
}

function findCloser(tokens, opener, from) {
  for (let index = from; index < tokens.length; index++) {
    if (canClose(tokens[index], opener)) return index;
  }
  return -1;
}

function textHtml(text) {
  return escapeHtml(text).replace(HARD_BREAK, "<br>\n").replace(LINE_END_SPACE, "\n");
}

function renderTokens(tokens) {
  let html = "";
  let index = 0;
  while (index < tokens.length) {
    const token = tokens[index];
    if (token.type === "text") {
      html += textHtml(token.text);
    } else if (token.type === "html") {
      html += token.html;
    } else {
      const closer = canOpen(token) ? findCloser(tokens, token, index + 1) : -1;
      if (closer < 0) {
        html += token.character.repeat(token.length);
      } else {
        const tag = EMPHASIS_TAGS[token.character][token.length];
        html += `<${tag}>${renderTokens(tokens.slice(index + 1, closer))}</${tag}>`;
        index = closer;
      }
    }
    index++;
  }
  return html;
}

function renderInline(text) {
  return renderTokens(tokenize(text));
}

module.exports = { renderInline };
