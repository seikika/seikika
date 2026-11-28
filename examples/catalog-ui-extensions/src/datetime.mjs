// Accept an absolute instant. Dates and offset-free local times are ambiguous here.
const instant = /^(\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01]))T(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d(?:\.\d{1,3})?(?:Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$/;

export function formatInstant({ value, locale, timeZone }) {
  if (typeof value !== "string") return;
  const parts = instant.exec(value);
  if (!parts) return;
  const date = new Date(value);
  const midnight = new Date(parts[1] + "T00:00:00Z");
  if (!Number.isFinite(+date) || !midnight.toISOString().startsWith(parts[1])) return;
  const formatter = new Intl.DateTimeFormat(locale, {
    year: "numeric", month: "short", day: "numeric", hour: "numeric", minute: "2-digit",
    second: "2-digit", timeZone, timeZoneName: "short",
  });
  return { iso: date.toISOString(), label: formatter.format(date), lang: formatter.resolvedOptions().locale };
}
