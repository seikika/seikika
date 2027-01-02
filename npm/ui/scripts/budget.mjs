// All HTTP representations occupy space in the executable. Count the offline
// templates once. The expanded report is an independent export metric.
export function inventory(files, html, { diagram, template, client, report }) {
  let plain = 0, gzip = 0, initialGzip = 0, mermaid = 0, styles = 0;
  for (const [name, file] of files) {
    plain += file.plain;
    gzip += file.gzip;
    if (html.includes(`"/assets/${name}"`)) initialGzip += file.gzip;
    if (name.startsWith("mermaid.")) mermaid += file.plain + file.gzip;
    if (name.endsWith(".css")) styles += file.plain + file.gzip;
  }
  const offline = client + template;
  const embedded = plain + gzip + Buffer.byteLength(html) + diagram + offline;
  return { plain, gzip, mermaid, styles, initialGzip, offline, embedded, report };
}

export function checkBudget(totals, external, extensions) {
  if (external !== (totals.mermaid === 0)) throw new Error("Unexpected Mermaid embedding");
  // Operator modules are not part of the stock distribution. Still report all metrics.
  if (extensions) return;
  const limits = {
    embedded: external ? 2_500_000 : 6_100_000,
    initialGzip: 525_000,
    styles: 300_000,
    offline: 4_096,
    report: 1_650_000,
  };
  for (const [metric, limit] of Object.entries(limits)) {
    const value = totals[metric];
    if (!Number.isSafeInteger(value) || value <= 0 || value > limit) {
      throw new Error(`UI ${metric}: ${value} bytes (limit ${limit})`);
    }
  }
}
