const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const ESCAPE_PATTERN = /[&<>"]/g;

function escapeHtml(text) {
  return text.replace(ESCAPE_PATTERN, (character) => ESCAPES[character]);
}

module.exports = { escapeHtml };
