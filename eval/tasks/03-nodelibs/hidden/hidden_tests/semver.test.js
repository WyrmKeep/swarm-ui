const test = require("node:test");
const assert = require("node:assert/strict");
const { parse, compare, satisfies } = require("../src/semver");

test("parse reads the three numbers and the prerelease", () => {
  assert.deepEqual(parse("1.2.3"), { major: 1, minor: 2, patch: 3, prerelease: [] });
  assert.deepEqual(parse("1.0.0-alpha.1"), { major: 1, minor: 0, patch: 0, prerelease: ["alpha", "1"] });
  assert.deepEqual(parse("0.0.0-0.3-x.7+build.5"), { major: 0, minor: 0, patch: 0, prerelease: ["0", "3-x", "7"] });
});

test("parse ignores build metadata", () => {
  assert.deepEqual(parse("1.2.3+001.abc"), { major: 1, minor: 2, patch: 3, prerelease: [] });
});

test("parse rejects malformed versions with the exact message", () => {
  const bad = ["", "1", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "1.2.03", "v1.2.3", " 1.2.3", "1.2.3 ", "1.2.3-", "1.2.3-01", "1.2.3-a..b", "1.2.3+", "1.2.3-a+", "-1.2.3", "1.2.3-a_b", "1.2.x"];
  for (const text of bad) {
    assert.throws(() => parse(text), { message: `invalid version: ${text}` }, JSON.stringify(text));
  }
});

test("parse accepts numeric identifiers of zero and leading-zero build identifiers", () => {
  assert.deepEqual(parse("1.2.3-0").prerelease, ["0"]);
  assert.deepEqual(parse("1.2.3-0a").prerelease, ["0a"]);
  assert.deepEqual(parse("1.2.3+01").prerelease, []);
});

test("compare orders by numbers, not text", () => {
  assert.equal(compare("1.2.3", "1.2.3"), 0);
  assert.equal(compare("1.2.3", "1.2.4"), -1);
  assert.equal(compare("1.10.0", "1.9.0"), 1);
  assert.equal(compare("2.0.0", "10.0.0"), -1);
});

test("compare puts prereleases below their release", () => {
  assert.equal(compare("1.0.0-alpha", "1.0.0"), -1);
  assert.equal(compare("1.0.0", "1.0.0-rc.1"), 1);
});

test("compare follows the semver prerelease ordering", () => {
  const ordered = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0"];
  for (let i = 0; i < ordered.length; i += 1) {
    for (let j = 0; j < ordered.length; j += 1) {
      assert.equal(compare(ordered[i], ordered[j]), Math.sign(i - j), `${ordered[i]} vs ${ordered[j]}`);
    }
  }
});

test("compare ignores build metadata and compares text identifiers as strings", () => {
  assert.equal(compare("1.0.0+a", "1.0.0+b"), 0);
  assert.equal(compare("1.0.0-Beta", "1.0.0-alpha"), -1);
  assert.equal(compare("1.0.0-1", "1.0.0-a"), -1);
});

test("compare throws for an invalid version", () => {
  assert.throws(() => compare("1.0", "1.0.0"), { message: "invalid version: 1.0" });
});

test("satisfies handles exact and operator comparators", () => {
  assert.equal(satisfies("1.2.3", "1.2.3"), true);
  assert.equal(satisfies("1.2.3", "=1.2.3"), true);
  assert.equal(satisfies("1.2.4", "1.2.3"), false);
  assert.equal(satisfies("1.2.3", ">1.2.3"), false);
  assert.equal(satisfies("1.2.4", ">1.2.3"), true);
  assert.equal(satisfies("1.2.3", ">=1.2.3"), true);
  assert.equal(satisfies("1.2.3", "<1.2.3"), false);
  assert.equal(satisfies("1.2.2", "<1.2.3"), true);
  assert.equal(satisfies("1.2.3", "<=1.2.3"), true);
});

test("satisfies ANDs comparators in a set and ORs sets", () => {
  assert.equal(satisfies("1.5.0", ">=1.2.0 <2.0.0"), true);
  assert.equal(satisfies("2.0.0", ">=1.2.0 <2.0.0"), false);
  assert.equal(satisfies("1.5.0", ">=1.2.0   <1.4.0"), false);
  assert.equal(satisfies("3.1.0", "<1.0.0 || >=3.0.0"), true);
  assert.equal(satisfies("2.0.0", "<1.0.0 || >=3.0.0"), false);
});

test("empty sets and wildcards match every release", () => {
  for (const range of ["", "*", "x", "X", "  ", "1.0.0 ||", "=*"]) {
    assert.equal(satisfies("9.9.9", range), true, JSON.stringify(range));
  }
});

test("partial versions expand to ranges", () => {
  assert.equal(satisfies("1.9.9", "1"), true);
  assert.equal(satisfies("2.0.0", "1"), false);
  assert.equal(satisfies("1.4.0", "1.x"), true);
  assert.equal(satisfies("1.2.9", "1.2"), true);
  assert.equal(satisfies("1.3.0", "1.2"), false);
  assert.equal(satisfies("1.2.9", "=1.2.x"), true);
  assert.equal(satisfies("1.3.0", "1.2.*"), false);
});

test("operators with partial versions", () => {
  assert.equal(satisfies("1.2.9", ">1.2"), false);
  assert.equal(satisfies("1.3.0", ">1.2"), true);
  assert.equal(satisfies("1.9.9", ">1"), false);
  assert.equal(satisfies("2.0.0", ">1"), true);
  assert.equal(satisfies("1.2.0", ">=1.2"), true);
  assert.equal(satisfies("1.1.9", ">=1.2"), false);
  assert.equal(satisfies("1.1.9", "<1.2"), true);
  assert.equal(satisfies("1.2.0", "<1.2"), false);
  assert.equal(satisfies("1.2.9", "<=1.2"), true);
  assert.equal(satisfies("1.3.0", "<=1.2"), false);
  assert.equal(satisfies("1.9.9", "<=1"), true);
  assert.equal(satisfies("2.0.0", "<=1"), false);
});

test("tilde ranges", () => {
  assert.equal(satisfies("1.2.3", "~1.2.3"), true);
  assert.equal(satisfies("1.2.9", "~1.2.3"), true);
  assert.equal(satisfies("1.3.0", "~1.2.3"), false);
  assert.equal(satisfies("1.2.2", "~1.2.3"), false);
  assert.equal(satisfies("1.2.9", "~1.2"), true);
  assert.equal(satisfies("1.3.0", "~1.2"), false);
  assert.equal(satisfies("1.9.0", "~1"), true);
  assert.equal(satisfies("2.0.0", "~1"), false);
});

test("caret ranges", () => {
  assert.equal(satisfies("1.9.9", "^1.2.3"), true);
  assert.equal(satisfies("2.0.0", "^1.2.3"), false);
  assert.equal(satisfies("1.2.2", "^1.2.3"), false);
  assert.equal(satisfies("0.2.9", "^0.2.3"), true);
  assert.equal(satisfies("0.3.0", "^0.2.3"), false);
  assert.equal(satisfies("0.0.3", "^0.0.3"), true);
  assert.equal(satisfies("0.0.4", "^0.0.3"), false);
  assert.equal(satisfies("1.9.0", "^1.2"), true);
  assert.equal(satisfies("1.1.9", "^1.2"), false);
  assert.equal(satisfies("1.0.1", "^1.x"), true);
  assert.equal(satisfies("0.0.9", "^0.0"), true);
  assert.equal(satisfies("0.1.0", "^0.0"), false);
  assert.equal(satisfies("0.9.0", "^0"), true);
  assert.equal(satisfies("1.0.0", "^0"), false);
  assert.equal(satisfies("0.2.5", "^0.2"), true);
  assert.equal(satisfies("0.3.0", "^0.2"), false);
  assert.equal(satisfies("0.0.0", "^0.0.0"), true);
  assert.equal(satisfies("0.0.1", "^0.0.0"), false);
});

test("prerelease versions only satisfy sets that mention their triple with a prerelease", () => {
  assert.equal(satisfies("1.2.3-beta.4", ">=1.2.3-beta.2 <2.0.0"), true);
  assert.equal(satisfies("1.2.3-beta.1", ">=1.2.3-beta.2 <2.0.0"), false);
  assert.equal(satisfies("1.2.4-beta.1", ">=1.2.3-beta.2 <2.0.0"), false);
  assert.equal(satisfies("2.0.0-rc.1", "^1.0.0"), false);
  assert.equal(satisfies("2.0.0-rc.1", "<2.0.0"), false);
  assert.equal(satisfies("1.5.0-rc.1", "^1.0.0"), false);
  assert.equal(satisfies("1.2.3-beta.4", "^1.2.3-beta.2"), true);
  assert.equal(satisfies("1.2.3", "^1.2.3-beta.2"), true);
  assert.equal(satisfies("1.2.3-beta.4", "~1.2.3-beta.2"), true);
  assert.equal(satisfies("1.0.0-alpha", "1.0.0-alpha"), true);
  assert.equal(satisfies("1.0.0-alpha", "1.0.0-beta"), false);
});

test("prerelease rule applies per set", () => {
  assert.equal(satisfies("1.2.3-beta.4", ">=1.2.3-beta.2 <1.2.3-beta.3 || ^1.0.0"), false);
  assert.equal(satisfies("1.2.3-beta.4", "^1.0.0 || >=1.2.3-beta.2 <2.0.0"), true);
});

test("build metadata of the version is ignored", () => {
  assert.equal(satisfies("1.2.3+build.9", "1.2.3"), true);
  assert.equal(satisfies("1.2.3+build.9", "^1.2.0"), true);
});

test("invalid ranges throw with the range as given", () => {
  for (const range of ["foo", ">=", ">=*", "1.x.3", "^", "~>1.2", "1.2.3.4", ">= 1.2.3", "1.2-beta", ">1.2.3 ||| <2"]) {
    assert.throws(() => satisfies("1.0.0", range), { message: `invalid range: ${range}` }, JSON.stringify(range));
  }
});

test("an invalid version throws like parse", () => {
  assert.throws(() => satisfies("1.0", "^1.0.0"), { message: "invalid version: 1.0" });
});

test("a bad set is reported even when an earlier set already matches", () => {
  assert.throws(() => satisfies("1.5.0", "^1.0.0 || foo"), { message: "invalid range: ^1.0.0 || foo" });
});
