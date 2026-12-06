const test = require("node:test");
const assert = require("node:assert/strict");
const { next, upcoming } = require("../src/cron");

function at(text) {
  return new Date(text);
}

function after(expression, text) {
  return next(expression, at(text)).toISOString();
}

test("every minute moves to the next minute and drops seconds", () => {
  assert.equal(after("* * * * *", "2024-01-01T00:00:30.500Z"), "2024-01-01T00:01:00.000Z");
});

test("the result is strictly later than the start", () => {
  assert.equal(after("* * * * *", "2024-01-01T00:00:00.000Z"), "2024-01-01T00:01:00.000Z");
  assert.equal(after("0 12 * * *", "2024-03-10T12:00:00.000Z"), "2024-03-11T12:00:00.000Z");
  assert.equal(after("0 12 * * *", "2024-03-10T11:59:59.999Z"), "2024-03-10T12:00:00.000Z");
});

test("the start date is not changed", () => {
  const start = at("2024-01-01T00:00:30.000Z");
  const result = next("* * * * *", start);
  assert.notEqual(result, start);
  assert.equal(start.toISOString(), "2024-01-01T00:00:30.000Z");
});

test("steps", () => {
  assert.equal(after("*/15 * * * *", "2024-05-05T10:07:00Z"), "2024-05-05T10:15:00.000Z");
  assert.equal(after("*/15 * * * *", "2024-05-05T10:45:00Z"), "2024-05-05T11:00:00.000Z");
  assert.equal(after("5/20 * * * *", "2024-05-05T10:06:00Z"), "2024-05-05T10:25:00.000Z");
  assert.equal(after("0 */6 * * *", "2024-05-05T07:00:00Z"), "2024-05-05T12:00:00.000Z");
});

test("ranges, lists and ranges with steps", () => {
  assert.equal(after("0 8-10 * * *", "2024-05-05T08:30:00Z"), "2024-05-05T09:00:00.000Z");
  assert.equal(after("0 8-18/5 * * *", "2024-05-05T09:00:00Z"), "2024-05-05T13:00:00.000Z");
  assert.equal(after("0 8-18/5 * * *", "2024-05-05T13:00:00Z"), "2024-05-05T18:00:00.000Z");
  assert.equal(after("10,40 * * * *", "2024-05-05T10:10:00Z"), "2024-05-05T10:40:00.000Z");
  assert.equal(after("1,2-4,10 * * * *", "2024-05-05T10:04:00Z"), "2024-05-05T10:10:00.000Z");
});

test("day of month step starts at 1", () => {
  assert.equal(after("0 0 */10 * *", "2024-01-12T00:00:00Z"), "2024-01-21T00:00:00.000Z");
  assert.equal(after("0 0 */10 * *", "2024-01-21T00:00:00Z"), "2024-01-31T00:00:00.000Z");
  assert.equal(after("0 0 */10 * *", "2024-01-31T00:00:00Z"), "2024-02-01T00:00:00.000Z");
});

test("month steps and rollover to the next year", () => {
  assert.equal(after("0 0 1 */3 *", "2024-01-02T00:00:00Z"), "2024-04-01T00:00:00.000Z");
  assert.equal(after("0 0 1 1 *", "2024-06-01T00:00:00Z"), "2025-01-01T00:00:00.000Z");
});

test("months that lack the day are skipped", () => {
  assert.equal(after("0 0 31 * *", "2024-04-01T00:00:00Z"), "2024-05-31T00:00:00.000Z");
  assert.equal(after("30 2 29 2 *", "2023-01-01T00:00:00Z"), "2024-02-29T02:30:00.000Z");
  assert.equal(after("0 0 29 2 *", "2024-03-01T00:00:00Z"), "2028-02-29T00:00:00.000Z");
});

test("impossible dates throw after searching", () => {
  assert.throws(() => next("0 0 30 2 *", at("2024-01-01T00:00:00Z")), { message: "no matching time" });
  assert.throws(() => next("0 0 31 4 *", at("2024-01-01T00:00:00Z")), { message: "no matching time" });
});

test("day of week", () => {
  assert.equal(after("0 9 * * MON", "2024-01-01T08:00:00Z"), "2024-01-01T09:00:00.000Z");
  assert.equal(after("0 9 * * MON", "2024-01-01T09:00:00Z"), "2024-01-08T09:00:00.000Z");
  assert.equal(after("0 9 * * 1-5", "2024-01-05T10:00:00Z"), "2024-01-08T09:00:00.000Z");
  assert.equal(after("0 9 * * fri", "2024-01-01T00:00:00Z"), "2024-01-05T09:00:00.000Z");
});

test("both 0 and 7 are Sunday", () => {
  assert.equal(after("0 0 * * 0", "2024-01-01T00:00:00Z"), "2024-01-07T00:00:00.000Z");
  assert.equal(after("0 0 * * 7", "2024-01-01T00:00:00Z"), "2024-01-07T00:00:00.000Z");
  assert.equal(after("0 0 * * 5-7", "2024-01-05T00:00:00Z"), "2024-01-06T00:00:00.000Z");
  assert.equal(after("0 0 * * 6-7", "2024-01-06T00:00:00Z"), "2024-01-07T00:00:00.000Z");
});

test("month names in any case", () => {
  assert.equal(after("0 0 1 jan,Jul *", "2024-02-01T00:00:00Z"), "2024-07-01T00:00:00.000Z");
  assert.equal(after("0 0 1 MAR-MAY *", "2024-04-01T00:00:00Z"), "2024-05-01T00:00:00.000Z");
});

test("restricted day of month and day of week match on either", () => {
  assert.equal(after("0 0 1 * 0", "2024-01-02T00:00:00Z"), "2024-01-07T00:00:00.000Z");
  assert.equal(after("0 0 1 * 0", "2024-01-07T00:00:00Z"), "2024-01-14T00:00:00.000Z");
  assert.equal(after("0 0 13 * 5", "2024-09-01T00:00:00Z"), "2024-09-06T00:00:00.000Z");
  assert.equal(after("0 0 13 * 5", "2024-09-06T00:00:00Z"), "2024-09-13T00:00:00.000Z");
});

test("one unrestricted day field means both must match", () => {
  assert.equal(after("0 0 */2 * 1", "2024-01-01T00:00:00Z"), "2024-01-15T00:00:00.000Z");
  assert.equal(after("0 0 1 * *", "2024-01-02T00:00:00Z"), "2024-02-01T00:00:00.000Z");
});

test("whitespace between fields is flexible", () => {
  assert.equal(after("  0   12\t*  * *  ", "2024-03-10T00:00:00Z"), "2024-03-10T12:00:00.000Z");
});

test("upcoming lists strictly increasing matches", () => {
  const found = upcoming("0 12 * * *", at("2024-03-10T12:00:00Z"), 3).map((date) => date.toISOString());
  assert.deepEqual(found, ["2024-03-11T12:00:00.000Z", "2024-03-12T12:00:00.000Z", "2024-03-13T12:00:00.000Z"]);
  assert.deepEqual(upcoming("* * * * *", at("2024-01-01T00:00:00Z"), 0), []);
  const hourly = upcoming("*/30 * * * *", at("2024-12-31T23:10:00Z"), 3).map((date) => date.toISOString());
  assert.deepEqual(hourly, ["2024-12-31T23:30:00.000Z", "2025-01-01T00:00:00.000Z", "2025-01-01T00:30:00.000Z"]);
});

test("invalid expressions throw with the text as given", () => {
  const bad = [
    "",
    "* * * *",
    "* * * * * *",
    "60 * * * *",
    "* 24 * * *",
    "* * 0 * *",
    "* * 32 * *",
    "* * * 0 *",
    "* * * 13 *",
    "* * * * 8",
    "5-3 * * * *",
    "*/0 * * * *",
    "a * * * *",
    "* * * FOO *",
    "* * * * MONDAY",
    "1-2-3 * * * *",
    "*/ * * * *",
    "1,,2 * * * *",
    "? * * * *",
    "JAN * * * *",
    "-5 * * * *",
  ];
  for (const expression of bad) {
    assert.throws(() => next(expression, at("2024-01-01T00:00:00Z")), { message: `invalid cron expression: ${expression}` }, JSON.stringify(expression));
  }
});
