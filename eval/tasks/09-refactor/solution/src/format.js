const { formatCents } = require("./money");

function formatText(invoice) {
  const out = [`Invoice for ${invoice.customer}`];
  for (const line of invoice.lines) {
    out.push(`${line.qty} x ${line.sku} @ ${formatCents(line.unitCents)} = ${formatCents(line.netCents)}`);
  }
  out.push(`Subtotal: ${formatCents(invoice.subtotalCents)}`);
  if (invoice.discountCents > 0) out.push(`Discount: -${formatCents(invoice.discountCents)}`);
  out.push(`Tax (${invoice.taxRate}%): ${formatCents(invoice.taxCents)}`);
  out.push(`Shipping: ${formatCents(invoice.shippingCents)}`);
  if (invoice.voucherCents > 0) out.push(`Voucher: -${formatCents(invoice.voucherCents)}`);
  out.push(`Total: ${formatCents(invoice.totalCents)}`);
  return out.join("\n") + "\n";
}

function formatJson(invoice) {
  const { customer, lines, subtotalCents, discountCents, taxCents, shippingCents, voucherCents, totalCents } = invoice;
  return JSON.stringify({ customer, lines, subtotalCents, discountCents, taxCents, shippingCents, voucherCents, totalCents }) + "\n";
}

module.exports = { formatText, formatJson };
