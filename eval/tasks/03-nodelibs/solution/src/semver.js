const IDENTIFIER = "[0-9A-Za-z-]+";
const NUMBER = "0|[1-9]\\d*";
const NUMERIC = /^\d+$/;
const VERSION = new RegExp(
  `^(${NUMBER})\\.(${NUMBER})\\.(${NUMBER})(?:-((?:${NUMBER}|\\d*[A-Za-z-][0-9A-Za-z-]*)(?:\\.(?:${NUMBER}|\\d*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\\+(${IDENTIFIER}(?:\\.${IDENTIFIER})*))?$`,
);
const PARTIAL = new RegExp(
  `^(?:(x|X|\\*)|(${NUMBER}|x|X|\\*)(?:\\.(${NUMBER}|x|X|\\*))?(?:\\.(${NUMBER}|x|X|\\*))?)(?:-([0-9A-Za-z.-]+))?(?:\\+([0-9A-Za-z.-]+))?$`,
);
const OPERATOR = /^(>=|<=|>|<|=|~|\^)?(.*)$/;
const WILDCARD = /^[xX*]$/;

function invalidVersion(text) {
  return new Error(`invalid version: ${text}`);
}

function parse(text) {
  const found = typeof text === "string" ? VERSION.exec(text) : null;
  if (!found) throw invalidVersion(text);
  return {
    major: Number(found[1]),
    minor: Number(found[2]),
    patch: Number(found[3]),
    prerelease: found[4] === undefined ? [] : found[4].split("."),
  };
}

function sign(difference) {
  return difference < 0 ? -1 : difference > 0 ? 1 : 0;
}

function compareIdentifiers(a, b) {
  const aNumeric = NUMERIC.test(a);
  const bNumeric = NUMERIC.test(b);
  if (aNumeric && bNumeric) return sign(Number(a) - Number(b));
  if (aNumeric) return -1;
  if (bNumeric) return 1;
  return a < b ? -1 : a > b ? 1 : 0;
}

function comparePrerelease(a, b) {
  if (a.length === 0 && b.length === 0) return 0;
  if (a.length === 0) return 1;
  if (b.length === 0) return -1;
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
    const result = compareIdentifiers(a[index], b[index]);
    if (result !== 0) return result;
  }
  return sign(a.length - b.length);
}

function compareParsed(a, b) {
  return (
    sign(a.major - b.major) ||
    sign(a.minor - b.minor) ||
    sign(a.patch - b.patch) ||
    comparePrerelease(a.prerelease, b.prerelease)
  );
}

function compare(a, b) {
  return compareParsed(parse(a), parse(b));
}

function full(major, minor, patch, prerelease = []) {
  return { major, minor, patch, prerelease };
}

function bound(operator, version) {
  return { operator, version };
}

function partial(text, range) {
  const found = PARTIAL.exec(text);
  if (!found) throw invalidRange(range);
  const [, alone, first, second, third, prerelease] = found;
  const parts = alone ? [] : [first, second, third].filter((part) => part !== undefined);
  const written = [];
  for (const part of parts) {
    if (WILDCARD.test(part)) break;
    written.push(Number(part));
  }
  const rest = parts.slice(written.length);
  if (rest.some((part) => !WILDCARD.test(part))) throw invalidRange(range);
  if (prerelease !== undefined && written.length !== 3) throw invalidRange(range);
  const tags = prerelease === undefined ? [] : prerelease.split(".");
  if (prerelease !== undefined) parse(`${written.join(".")}-${prerelease}`);
  return { written, tags };
}

function invalidRange(range) {
  return new Error(`invalid range: ${range}`);
}

function lowest(written, tags) {
  const [major = 0, minor = 0, patch = 0] = written;
  return full(major, minor, patch, tags);
}

function raise(written, index) {
  const next = [...written, 0, 0, 0].slice(0, 3);
  next[index] += 1;
  for (let rest = index + 1; rest < 3; rest += 1) next[rest] = 0;
  return full(next[0], next[1], next[2]);
}

function rewrite(comparator, range) {
  const [, operator = "", text] = OPERATOR.exec(comparator);
  if (WILDCARD.test(text) || text === "") {
    if (operator !== "" && operator !== "=") throw invalidRange(range);
    return [bound(">=", full(0, 0, 0))];
  }
  const { written, tags } = partial(text, range);
  if (written.length === 0) {
    if (operator !== "" && operator !== "=") throw invalidRange(range);
    return [bound(">=", full(0, 0, 0))];
  }
  const count = written.length;
  const low = lowest(written, tags);
  if (operator === "" || operator === "=") {
    if (count === 3) return [bound("=", low)];
    return [bound(">=", low), bound("<", raise(written, count - 1))];
  }
  if (operator === "~") {
    return [bound(">=", low), bound("<", raise(written, count === 1 ? 0 : 1))];
  }
  if (operator === "^") {
    const firstNonZero = written.findIndex((part) => part !== 0);
    const index = firstNonZero === -1 ? count - 1 : firstNonZero;
    return [bound(">=", low), bound("<", raise(written, index))];
  }
  if (count === 3) return [bound(operator, low)];
  if (operator === ">") return [bound(">=", raise(written, count - 1))];
  if (operator === "<=") return [bound("<", raise(written, count - 1))];
  return [bound(operator, low)];
}

function holds(version, { operator, version: target }) {
  const result = compareParsed(version, target);
  return {
    "=": result === 0,
    ">": result > 0,
    ">=": result >= 0,
    "<": result < 0,
    "<=": result <= 0,
  }[operator];
}

function sameTriple(a, b) {
  return a.major === b.major && a.minor === b.minor && a.patch === b.patch;
}

function satisfiesSet(version, bounds) {
  if (!bounds.every((one) => holds(version, one))) return false;
  if (version.prerelease.length === 0) return true;
  return bounds.some((one) => one.version.prerelease.length > 0 && sameTriple(one.version, version));
}

function satisfies(version, range) {
  const parsed = parse(version);
  if (typeof range !== "string") throw invalidRange(range);
  const sets = range.split("||").map((set) => {
    const comparators = set.trim() === "" ? [] : set.trim().split(/\s+/);
    const bounds = comparators.flatMap((comparator) => rewrite(comparator, range));
    return bounds.length === 0 ? [bound(">=", full(0, 0, 0))] : bounds;
  });
  return sets.some((bounds) => satisfiesSet(parsed, bounds));
}

module.exports = { parse, compare, satisfies };
