const { hasAtMostTwoDecimals } = require("./money");

const MAX_TAX_RATE = 100;
const COUPONS = ["SAVE10", "SAVE25", "FREESHIP", "FIVEOFF"];

class OrderError extends Error {}

function isNumber(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function validateOrder(order) {
  if (order === null || typeof order !== "object" || Array.isArray(order)) {
    throw new OrderError("order must be an object");
  }
  if (typeof order.customer !== "string" || order.customer.trim() === "") {
    throw new OrderError("customer is required");
  }
  if (!Array.isArray(order.items) || order.items.length === 0) {
    throw new OrderError("order has no items");
  }
  order.items.forEach((item, index) => {
    const label = `item ${index + 1}`;
    if (item === null || typeof item !== "object" || typeof item.sku !== "string" || item.sku === "") {
      throw new OrderError(`${label}: sku is required`);
    }
    if (!Number.isInteger(item.qty) || item.qty < 1) {
      throw new OrderError(`${label}: qty must be a whole number of at least 1`);
    }
    if (!isNumber(item.price) || item.price < 0 || !hasAtMostTwoDecimals(item.price)) {
      throw new OrderError(`${label}: price must be a number of at least 0 with at most two decimals`);
    }
  });
  if (order.taxRate !== undefined) {
    const rate = order.taxRate;
    if (!isNumber(rate) || rate < 0 || rate > MAX_TAX_RATE || !hasAtMostTwoDecimals(rate)) {
      throw new OrderError("taxRate must be a number from 0 to 100 with at most two decimals");
    }
  }
  if (order.coupon !== undefined && !COUPONS.includes(order.coupon)) {
    throw new OrderError(`unknown coupon: ${order.coupon}`);
  }
}

module.exports = { validateOrder, OrderError };
