const { escapeHtml } = require("./escape");
const { renderInline } = require("./inline");

const MAX_HEADING_LEVEL = 6;
const MIN_FENCE_LENGTH = 3;
const FENCE_OPEN = new RegExp(`^(\`{${MIN_FENCE_LENGTH},})([^\`]*)$`);
const FENCE_CLOSE = /^`+$/;
const LANGUAGE_WORD = /^[A-Za-z0-9_+-]+$/;
const HEADING = new RegExp(`^(#{1,${MAX_HEADING_LEVEL}})(?:[ \\t]+(.*))?$`);
const RULE = /^(?:-{3,}|\*{3,}|_{3,})$/;
const BULLET_ITEM = /^[-*+][ \t]+(\S.*)$/;
const NUMBER_ITEM = /^(\d{1,9})\.[ \t]+(\S.*)$/;
const DELIMITER_CELL = /^(:)?-+(:)?$/;
const PIPE = "|";
const QUOTE_MARK = ">";
const ESCAPED_PIPE = "\\|";
const FIRST_NUMBER = 1;

function classifyItem(trimmed) {
  const bullet = BULLET_ITEM.exec(trimmed);
  if (bullet) return { kind: "ul", text: bullet[1] };
  const number = NUMBER_ITEM.exec(trimmed);
  if (number) return { kind: "ol", number: Number(number[1]), text: number[2] };
  return null;
}

function splitRow(line) {
  let row = line.trim();
  if (row.startsWith(PIPE)) row = row.slice(1);
  if (row.endsWith(PIPE) && !row.endsWith(ESCAPED_PIPE)) row = row.slice(0, -1);
  const cells = [];
  let cell = "";
  for (let position = 0; position < row.length; position++) {
    if (row.startsWith(ESCAPED_PIPE, position)) {
      cell += PIPE;
      position++;
    } else if (row[position] === PIPE) {
      cells.push(cell.trim());
      cell = "";
    } else {
      cell += row[position];
    }
  }
  cells.push(cell.trim());
  return cells;
}

function parseDelimiter(line, count) {
  if (!line.includes(PIPE)) return null;
  const cells = splitRow(line);
  if (cells.length !== count) return null;
  const alignments = [];
  for (const cell of cells) {
    const found = DELIMITER_CELL.exec(cell);
    if (!found) return null;
    if (found[1] && found[2]) alignments.push("center");
    else if (found[1]) alignments.push("left");
    else if (found[2]) alignments.push("right");
    else alignments.push(null);
  }
  return alignments;
}

function tableAt(lines, index) {
  if (!lines[index].includes(PIPE) || index + 1 >= lines.length) return null;
  const header = splitRow(lines[index]);
  const alignments = parseDelimiter(lines[index + 1], header.length);
  return alignments ? { header, alignments } : null;
}

function isBlank(line) {
  return line.trim() === "";
}

function startsBlock(lines, index) {
  const trimmed = lines[index].trim();
  return (
    FENCE_OPEN.test(trimmed) ||
    HEADING.test(trimmed) ||
    RULE.test(trimmed) ||
    trimmed.startsWith(QUOTE_MARK) ||
    tableAt(lines, index) !== null ||
    classifyItem(trimmed.trimStart()) !== null
  );
}

function cellHtml(tag, text, alignment) {
  const style = alignment ? ` style="text-align:${alignment}"` : "";
  return `<${tag}${style}>${renderInline(text)}</${tag}>`;
}

function rowHtml(tag, cells, alignments) {
  const html = alignments.map((alignment, column) => cellHtml(tag, cells[column] ?? "", alignment));
  return `<tr>${html.join("")}</tr>`;
}

function parseFence(lines, index, fence) {
  const length = fence[1].length;
  const word = fence[2].trim().split(/\s+/)[0];
  const className = LANGUAGE_WORD.test(word) ? ` class="language-${word}"` : "";
  let end = index + 1;
  while (end < lines.length) {
    const trimmed = lines[end].trim();
    if (FENCE_CLOSE.test(trimmed) && trimmed.length >= length) break;
    end++;
  }
  const body = lines.slice(index + 1, end).map((line) => `${escapeHtml(line)}\n`);
  return { html: `<pre><code${className}>${body.join("")}</code></pre>`, next: end + 1 };
}

function parseQuote(lines, index) {
  const inner = [];
  let end = index;
  while (end < lines.length && lines[end].trim().startsWith(QUOTE_MARK)) {
    const content = lines[end].trim().slice(QUOTE_MARK.length);
    inner.push(content.startsWith(" ") ? content.slice(1) : content);
    end++;
  }
  return { html: ["<blockquote>", ...parseBlocks(inner), "</blockquote>"].join("\n"), next: end };
}

function parseTable(lines, index, table) {
  const out = ["<table>", "<thead>", rowHtml("th", table.header, table.alignments), "</thead>"];
  let end = index + 2;
  const rows = [];
  while (end < lines.length && lines[end].includes(PIPE) && !isBlank(lines[end])) {
    rows.push(rowHtml("td", splitRow(lines[end]), table.alignments));
    end++;
  }
  if (rows.length) out.push("<tbody>", ...rows, "</tbody>");
  out.push("</table>");
  return { html: out.join("\n"), next: end };
}

function parseList(lines, index, first) {
  const items = [];
  let end = index;
  while (end < lines.length && !isBlank(lines[end])) {
    const item = classifyItem(lines[end].trimStart());
    if (item && item.kind === first.kind) {
      items.push([item.text]);
    } else if (startsBlock(lines, end)) {
      break;
    } else {
      items[items.length - 1].push(lines[end].trimStart());
    }
    end++;
  }
  let open = `<${first.kind}>`;
  if (first.kind === "ol" && first.number !== FIRST_NUMBER) open = `<ol start="${first.number}">`;
  const html = items.map((item) => `<li>${renderInline(item.join("\n").trimEnd())}</li>`);
  return { html: [open, ...html, `</${first.kind}>`].join("\n"), next: end };
}

function parseParagraph(lines, index) {
  let end = index + 1;
  while (end < lines.length && !isBlank(lines[end]) && !startsBlock(lines, end)) end++;
  const text = lines
    .slice(index, end)
    .map((line) => line.trimStart())
    .join("\n")
    .trimEnd();
  return { html: `<p>${renderInline(text)}</p>`, next: end };
}

function parseBlocks(lines) {
  const blocks = [];
  let index = 0;
  while (index < lines.length) {
    const trimmed = lines[index].trim();
    let parsed;
    let fence;
    let table;
    let item;
    if (trimmed === "") {
      index++;
      continue;
    } else if ((fence = FENCE_OPEN.exec(trimmed))) {
      parsed = parseFence(lines, index, fence);
    } else if (HEADING.test(trimmed)) {
      const found = HEADING.exec(trimmed);
      const level = found[1].length;
      parsed = { html: `<h${level}>${renderInline((found[2] ?? "").trim())}</h${level}>`, next: index + 1 };
    } else if (RULE.test(trimmed)) {
      parsed = { html: "<hr>", next: index + 1 };
    } else if (trimmed.startsWith(QUOTE_MARK)) {
      parsed = parseQuote(lines, index);
    } else if ((table = tableAt(lines, index))) {
      parsed = parseTable(lines, index, table);
    } else if ((item = classifyItem(lines[index].trimStart()))) {
      parsed = parseList(lines, index, item);
    } else {
      parsed = parseParagraph(lines, index);
    }
    blocks.push(parsed.html);
    index = parsed.next;
  }
  return blocks;
}

module.exports = { parseBlocks };
