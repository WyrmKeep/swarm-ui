const MS_PER_MINUTE = 60_000;
const SEARCH_YEARS = 8;
const FIELD_COUNT = 5;
const MONTH_NAMES = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const WEEKDAY_NAMES = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const SUNDAY = 0;
const SUNDAY_ALIAS = 7;
const PART = /^(\*|[A-Za-z0-9]+(?:-[A-Za-z0-9]+)?)(?:\/(\d+))?$/;
const FIELDS = [
  { min: 0, max: 59 },
  { min: 0, max: 23 },
  { min: 1, max: 31 },
  { min: 1, max: 12, names: MONTH_NAMES, offset: 1 },
  { min: 0, max: 7, names: WEEKDAY_NAMES, offset: 0 },
];

function invalid(expression) {
  return new Error(`invalid cron expression: ${expression}`);
}

function value(token, field) {
  if (/^\d+$/.test(token)) return Number(token);
  const named = field.names ? field.names.indexOf(token.toUpperCase()) : -1;
  return named === -1 ? NaN : named + field.offset;
}

function expandPart(part, field) {
  const found = PART.exec(part);
  if (!found) return null;
  const step = found[2] === undefined ? 1 : Number(found[2]);
  if (step < 1) return null;
  let from = field.min;
  let to = field.max;
  if (found[1] !== "*") {
    const [low, high] = found[1].split("-");
    from = value(low, field);
    to = high === undefined ? (found[2] === undefined ? from : field.max) : value(high, field);
  }
  if (!(from >= field.min && to <= field.max && from <= to)) return null;
  const values = [];
  for (let current = from; current <= to; current += step) values.push(current);
  return values;
}

function parseField(text, field) {
  const values = new Set();
  for (const part of text.split(",")) {
    const expanded = expandPart(part, field);
    if (expanded === null) return null;
    for (const one of expanded) values.add(one);
  }
  return values;
}

function parse(expression) {
  const texts = String(expression).trim().split(/\s+/);
  if (texts.length !== FIELD_COUNT) throw invalid(expression);
  const sets = texts.map((text, index) => parseField(text, FIELDS[index]));
  if (sets.some((set) => set === null)) throw invalid(expression);
  if (sets[4].has(SUNDAY_ALIAS)) sets[4].add(SUNDAY);
  return {
    minutes: sets[0],
    hours: sets[1],
    days: sets[2],
    months: sets[3],
    weekdays: sets[4],
    daysRestricted: !texts[2].startsWith("*"),
    weekdaysRestricted: !texts[4].startsWith("*"),
  };
}

function dayMatches(schedule, time) {
  const dayOfMonth = schedule.days.has(time.getUTCDate());
  const dayOfWeek = schedule.weekdays.has(time.getUTCDay());
  if (schedule.daysRestricted && schedule.weekdaysRestricted) return dayOfMonth || dayOfWeek;
  return dayOfMonth && dayOfWeek;
}

function next(expression, after) {
  const schedule = parse(expression);
  const time = new Date(after.getTime() - (after.getTime() % MS_PER_MINUTE) + MS_PER_MINUTE);
  if (after.getTime() % MS_PER_MINUTE < 0) time.setTime(time.getTime() - MS_PER_MINUTE);
  const limit = new Date(after.getTime());
  limit.setUTCFullYear(limit.getUTCFullYear() + SEARCH_YEARS);
  while (time <= limit) {
    if (!schedule.months.has(time.getUTCMonth() + 1)) {
      time.setUTCMonth(time.getUTCMonth() + 1, 1);
      time.setUTCHours(0, 0, 0, 0);
    } else if (!dayMatches(schedule, time)) {
      time.setUTCDate(time.getUTCDate() + 1);
      time.setUTCHours(0, 0, 0, 0);
    } else if (!schedule.hours.has(time.getUTCHours())) {
      time.setUTCHours(time.getUTCHours() + 1, 0, 0, 0);
    } else if (!schedule.minutes.has(time.getUTCMinutes())) {
      time.setTime(time.getTime() + MS_PER_MINUTE);
    } else {
      return time;
    }
  }
  throw new Error("no matching time");
}

function upcoming(expression, after, count) {
  const found = [];
  let current = after;
  for (let index = 0; index < count; index += 1) {
    current = next(expression, current);
    found.push(current);
  }
  return found;
}

module.exports = { next, upcoming };
