// Translate a Lighthouse Result into the NDJSON slot consumed by builtin:runner.
import { readFileSync } from 'node:fs';

const [path] = process.argv.slice(2);
if (!path) throw new Error('Usage: node records.mjs REPORT.json');
const report = JSON.parse(readFileSync(path, 'utf8'));
if (report.runtimeError) throw new Error('Lighthouse run failed: ' + report.runtimeError.message);
const page = report.finalDisplayedUrl || report.finalUrl || report.requestedUrl;
if (!page || !report.fetchTime || !report.lighthouseVersion) {
  throw new Error('Missing Lighthouse URL, timestamp or version');
}

const categories = ['performance', 'accessibility', 'best-practices', 'seo'];
if ('agentic-browsing' in (report.categories ?? {})) categories.push('agentic-browsing');
const records = categories.map(category => {
  const score = report.categories?.[category]?.score;
  if (!Number.isFinite(score) || score < 0 || score > 1) {
    throw new Error('Missing or invalid Lighthouse score: ' + category);
  }
  return {
    type: 'record', kind: 'category', externalId: page + '#' + category,
    data: { page, category, score: Math.round(score * 100),
      observedAt: report.fetchTime, version: report.lighthouseVersion }
  };
});
for (const record of records) console.log(JSON.stringify(record));
