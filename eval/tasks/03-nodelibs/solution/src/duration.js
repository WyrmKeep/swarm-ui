const FIELDS = ["years", "months", "weeks", "days", "hours", "minutes", "seconds"];
const DATE_LETTERS = { years: "Y", months: "M", weeks: "W", days: "D" };
const TIME_LETTERS = { hours: "H", minutes: "M", seconds: "S" };
const SECONDS_PER = {
  years: 365 * 86400,
  months: 30 * 86400,
  weeks: 7 * 86400,
  days: 86400,
  hours: 3600,
  minutes: 60,
  seconds: 1,
};
const WHOLE = /^P(?:(\d+)Y)?(?:(\d+)M)?(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?)?$/;

function parse(text) {
  const found = typeof text === "string" ? WHOLE.exec(text) : null;
  const designators = found ? found.slice(1) : [];
  const empty = designators.every((part) => part === undefined);
  const dangling = typeof text === "string" && text.endsWith("T");
  if (!found || empty || dangling) throw new Error(`invalid duration: ${text}`);
  const parts = {};
  FIELDS.forEach((field, index) => {
    parts[field] = designators[index] === undefined ? 0 : Number(designators[index]);
  });
  return parts;
}

function toSeconds(parts) {
  return FIELDS.reduce((total, field) => total + (parts[field] ?? 0) * SECONDS_PER[field], 0);
}

function format(parts) {
  const amounts = {};
  for (const field of FIELDS) {
    const amount = parts[field] === undefined ? 0 : parts[field];
    if (typeof amount !== "number" || !Number.isFinite(amount) || amount < 0) throw new Error("invalid duration");
    amounts[field] = amount;
  }
  const date = Object.keys(DATE_LETTERS).filter((field) => amounts[field] !== 0);
  const time = Object.keys(TIME_LETTERS).filter((field) => amounts[field] !== 0);
  if (date.length === 0 && time.length === 0) return "PT0S";
  const dateText = date.map((field) => `${amounts[field]}${DATE_LETTERS[field]}`).join("");
  const timeText = time.map((field) => `${amounts[field]}${TIME_LETTERS[field]}`).join("");
  return `P${dateText}${time.length === 0 ? "" : `T${timeText}`}`;
}

module.exports = { parse, toSeconds, format };
