const { toCents, divideHalfUp } = require("./money");

const SHIPPING_CENTS = 599;
const FREE_SHIPPING_FROM_CENTS = 5000;
const VOUCHER_CENTS = 500;
const PERCENT_COUPONS = { SAVE10: 10, SAVE25: 25 };
const PERCENT_DENOMINATOR = 100;
const BASIS_POINTS_PER_PERCENT = 100;
const BASIS_POINT_DENOMINATOR = 10000;

function computeInvoice(order) {
  const basisPoints = Math.round((order.taxRate ?? 0) * BASIS_POINTS_PER_PERCENT);
  const percent = PERCENT_COUPONS[order.coupon] ?? 0;
  const lines = order.items.map((item) => {
    const unitCents = toCents(item.price);
    const netCents = item.qty * unitCents;
    const discountCents = divideHalfUp(netCents * percent, PERCENT_DENOMINATOR);
    const taxCents = divideHalfUp((netCents - discountCents) * basisPoints, BASIS_POINT_DENOMINATOR);
    return { sku: item.sku, qty: item.qty, unitCents, netCents, discountCents, taxCents };
  });
  const sum = (key) => lines.reduce((total, line) => total + line[key], 0);
  const subtotalCents = sum("netCents");
  const discountCents = sum("discountCents");
  const taxCents = sum("taxCents");
  const discountedCents = subtotalCents - discountCents;
  const free = discountedCents >= FREE_SHIPPING_FROM_CENTS || order.coupon === "FREESHIP";
  const shippingCents = free ? 0 : SHIPPING_CENTS;
  const beforeVoucher = discountedCents + taxCents + shippingCents;
  const voucherCents = order.coupon === "FIVEOFF" ? VOUCHER_CENTS : 0;
  return {
    customer: order.customer,
    taxRate: order.taxRate ?? 0,
    lines,
    subtotalCents,
    discountCents,
    taxCents,
    shippingCents,
    voucherCents,
    totalCents: beforeVoucher - voucherCents,
  };
}

module.exports = { computeInvoice };
