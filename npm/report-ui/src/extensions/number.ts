/** A number as the core's `num` writes one: whole numbers and those of 100 or more rounded half away
 * from zero and grouped, others to one decimal place; nothing is a dash. Other values as `String`. */
export function formatNumber(value: unknown) {
  if (value == null) return "—";
  if (typeof value !== "number" || !Number.isFinite(value)) return String(value);
  if (!Number.isInteger(value) && Math.abs(value) < 100) return value.toFixed(1);
  return (Math.sign(value) * Math.round(Math.abs(value))).toLocaleString("en-US");
}
