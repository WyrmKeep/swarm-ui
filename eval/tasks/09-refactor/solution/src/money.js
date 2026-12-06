const CENTS_PER_UNIT = 100;
const ROUNDING_TOLERANCE = 1e-6;
const CENT_DIGITS = 2;

function toCents(price) {
  return Math.round(price * CENTS_PER_UNIT);
}

function hasAtMostTwoDecimals(value) {
  const scaled = value * CENTS_PER_UNIT;
  return Math.abs(scaled - Math.round(scaled)) < ROUNDING_TOLERANCE;
}

function formatCents(cents) {
  const sign = cents < 0 ? "-" : "";
  const absolute = Math.abs(cents);
  const whole = Math.floor(absolute / CENTS_PER_UNIT);
  const fraction = String(absolute % CENTS_PER_UNIT).padStart(CENT_DIGITS, "0");
  return `${sign}${whole}.${fraction}`;
}

function divideHalfUp(numerator, denominator) {
  return Math.floor((2 * numerator + denominator) / (2 * denominator));
}

module.exports = { toCents, hasAtMostTwoDecimals, formatCents, divideHalfUp };
