const SHIPPING = 5.99;
const FREE_SHIPPING_FROM = 50;
const COUPONS = {
  SAVE10: 0.1,
  SAVE25: 0.25,
};

function computeInvoice(order) {
  let subtotal = 0;
  const lines = order.items.map((item) => {
    const total = item.qty * item.price;
    subtotal += total;
    return { sku: item.sku, qty: item.qty, price: item.price, total };
  });
  let discount = 0;
  if (COUPONS[order.coupon]) {
    discount = subtotal * COUPONS[order.coupon];
  }
  const taxable = subtotal - discount;
  const tax = (taxable * (order.taxRate || 0)) / 100;
  let shipping = SHIPPING;
  if (taxable > FREE_SHIPPING_FROM || order.coupon === "FREESHIP") {
    shipping = 0;
  }
  let total = taxable + tax + shipping;
  if (order.coupon === "FIVEOFF") {
    total = total - 5;
  }
  return { customer: order.customer, lines, subtotal, discount, tax, shipping, total, taxRate: order.taxRate || 0 };
}

function formatInvoice(invoice) {
  const out = [`INVOICE - ${invoice.customer}`];
  for (const line of invoice.lines) {
    out.push(`${line.qty} x ${line.sku} @ $${line.price} = $${line.total}`);
  }
  out.push(`subtotal $${invoice.subtotal}`);
  if (invoice.discount) out.push(`discount -$${invoice.discount}`);
  out.push(`tax(${invoice.taxRate}) $${invoice.tax}`);
  out.push(`shipping $${invoice.shipping}`);
  out.push(`TOTAL $${invoice.total.toFixed(2)}`);
  return out.join("\n") + "\n";
}

module.exports = { computeInvoice, formatInvoice };
