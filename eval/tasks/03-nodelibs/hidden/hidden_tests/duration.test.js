const test = require("node:test");
const assert = require("node:assert/strict");
const { parse, toSeconds, format } = require("../src/duration");

const ZERO = { years: 0, months: 0, weeks: 0, days: 0, hours: 0, minutes: 0, seconds: 0 };

test("parse reads date and time components", () => {
  assert.deepEqual(parse("P1Y2M3DT4H5M6S"), { years: 1, months: 2, weeks: 0, days: 3, hours: 4, minutes: 5, seconds: 6 });
  assert.deepEqual(parse("P2W"), { ...ZERO, weeks: 2 });
  assert.deepEqual(parse("PT36H"), { ...ZERO, hours: 36 });
  assert.deepEqual(parse("P0D"), ZERO);
  assert.deepEqual(parse("PT0S"), ZERO);
});

test("months and minutes are told apart by the T", () => {
  assert.deepEqual(parse("P3M"), { ...ZERO, months: 3 });
  assert.deepEqual(parse("PT3M"), { ...ZERO, minutes: 3 });
  assert.deepEqual(parse("P1M1DT1M"), { ...ZERO, months: 1, days: 1, minutes: 1 });
});

test("only seconds may have a fraction", () => {
  assert.deepEqual(parse("PT1.5S"), { ...ZERO, seconds: 1.5 });
  assert.deepEqual(parse("PT0.25S"), { ...ZERO, seconds: 0.25 });
  for (const bad of ["PT1.5M", "P1.5D", "PT1.S", "PT.5S", "PT1,5S"]) {
    assert.throws(() => parse(bad), { message: `invalid duration: ${bad}` }, bad);
  }
});

test("order, case, signs, spaces and empty forms are rejected", () => {
  const bad = ["", "P", "PT", "P1DT", "1D", "p1d", "P1d", "PT1H1D", "P1D1Y", "PT1S1M", "P-1D", "-P1D", "P 1D", " P1D", "P1D ", "P1Y1Y", "PT1H1H", "P1DT1D", "PD", "P1", "PT5", "P1W1W", "T1H"];
  for (const text of bad) {
    assert.throws(() => parse(text), { message: `invalid duration: ${text}` }, JSON.stringify(text));
  }
});

test("toSeconds uses 365-day years and 30-day months", () => {
  assert.equal(toSeconds(parse("PT90S")), 90);
  assert.equal(toSeconds(parse("P1D")), 86400);
  assert.equal(toSeconds(parse("P1W")), 604800);
  assert.equal(toSeconds(parse("P1M")), 2592000);
  assert.equal(toSeconds(parse("P1Y")), 31536000);
  assert.equal(toSeconds(parse("P1DT1H1M1.5S")), 86400 + 3600 + 60 + 1.5);
});

test("toSeconds treats missing fields as zero", () => {
  assert.equal(toSeconds({ hours: 2 }), 7200);
  assert.equal(toSeconds({}), 0);
});

test("format writes canonical text", () => {
  assert.equal(format({ years: 1, months: 2, days: 3, hours: 4, minutes: 5, seconds: 6 }), "P1Y2M3DT4H5M6S");
  assert.equal(format({ weeks: 2 }), "P2W");
  assert.equal(format({ hours: 36 }), "PT36H");
  assert.equal(format({ days: 1, seconds: 1.5 }), "P1DT1.5S");
  assert.equal(format({ years: 1, weeks: 2, days: 3 }), "P1Y2W3D");
  assert.equal(format({ minutes: 5 }), "PT5M");
});

test("format of nothing is PT0S", () => {
  assert.equal(format(ZERO), "PT0S");
  assert.equal(format({}), "PT0S");
  assert.equal(format(parse("P0D")), "PT0S");
});

test("format does not carry between units", () => {
  assert.equal(format(parse("PT90M")), "PT90M");
  assert.equal(format(parse("PT100S")), "PT100S");
  assert.equal(format(parse("P0Y0M5D")), "P5D");
});

test("format round-trips canonical text", () => {
  for (const text of ["P1Y2M3DT4H5M6S", "P2W", "PT0.5S", "P1M", "PT1M", "P10DT10H"]) {
    assert.equal(format(parse(text)), text);
  }
});

test("format rejects bad numbers", () => {
  for (const bad of [-1, NaN, Infinity, "3", null]) {
    assert.throws(() => format({ days: bad }), { message: "invalid duration" }, String(bad));
  }
});
