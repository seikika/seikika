// Read the "Check what carries over" table of the migration guide for the operator explainer, so the
// interactive checklist and the guide cannot say different things. Also check that the stages in
// src/data/backstage-move.json cover the guide's numbered steps.
//   node npm/site/scripts/backstage-move-data.mjs            write .generated/backstage-move.json
//   node npm/site/scripts/backstage-move-data.mjs --check    check only
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const GUIDE = '/operators/migrate-from-backstage/';

/** What the guide's middle column means for a reader. An answer in new words stops the build. */
export function verdict(answer) {
  if (/^Yes\b/.test(answer)) return 'arrives';
  if (/^(If you|Changed\b)/.test(answer)) return 'work';
  if (/^Only in the Next edition$/.test(answer)) return 'next';
  if (/^No$/.test(answer)) return 'none';
  throw new Error(`the migration guide answers "${answer}", which the checklist cannot place`);
}

/** The links, code and plain text of one table cell. Other Markdown is refused, so none shows as raw text. */
export function inline(markdown) {
  const parts = [];
  let rest = markdown.trim();
  while (rest) {
    const m = /^(?:\[([^\]]+)\]\(([^)\s]+)\)|`([^`]+)`|([^[`]+))/.exec(rest);
    if (!m) throw new Error(`cannot read "${rest}" in the migration guide's table`);
    if (m[1]) parts.push({ text: m[1].replaceAll('`', ''), href: m[2].startsWith('#') ? GUIDE + m[2] : m[2] });
    else if (m[3]) parts.push({ text: m[3], code: true });
    else if (/\*\*|<|!\s*$/.test(m[4])) throw new Error(`cannot show "${m[4]}" from the migration guide's table`);
    else parts.push({ text: m[4] });
    rest = rest.slice(m[0].length);
  }
  return parts;
}

export function carryOver(guide) {
  const section = guide.split(/^## /m).find(part => part.startsWith('Check what carries over'));
  if (!section) throw new Error('the migration guide has no "Check what carries over" section');
  const rows = section.split('\n').filter(line => line.startsWith('|')).slice(2)
    .map(line => line.replace(/^\||\|\s*$/g, '').split(/(?<!\\)\|/).map(cell => cell.trim()));
  if (rows.length < 10 || rows.some(row => row.length !== 3)) throw new Error('the carry-over table has changed its shape');
  return rows.map(([what, answer, detail], id) => ({ id, what: inline(what), answer: inline(answer), verdict: verdict(answer), detail: inline(detail) }));
}

/** The guide's numbered steps with their addresses. Every step belongs to a stage. */
export function guideSteps(guide, stages) {
  const steps = [...guide.matchAll(/^## (\d+)\. (.+)$/gm)].map(([, n, title]) => ({
    n: Number(n), title, href: `${GUIDE}#${n}-${title.toLowerCase().replace(/[^a-z0-9 -]/g, '').replaceAll(' ', '-')}`,
  }));
  const named = new Set(stages.flatMap(stage => stage.guide));
  const missing = steps.filter(step => !named.has(step.n)).map(step => step.n);
  const unknown = [...named].filter(n => !steps.some(step => step.n === n));
  if (!steps.length || missing.length || unknown.length) {
    throw new Error(`backstage-move.json and the migration guide disagree on steps: missing ${missing}, unknown ${unknown}`);
  }
  return steps;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const site = fileURLToPath(new URL('../', import.meta.url));
  const guide = readFileSync(join(site, 'src/content/docs/operators/migrate-from-backstage.md'), 'utf8');
  const { stages } = JSON.parse(readFileSync(join(site, 'src/data/backstage-move.json'), 'utf8'));
  const data = { rows: carryOver(guide), steps: guideSteps(guide, stages) };
  if (!process.argv.includes('--check')) {
    mkdirSync(join(site, '.generated'), { recursive: true });
    writeFileSync(join(site, '.generated/backstage-move.json'), JSON.stringify(data));
  }
  console.log(`backstage move: ${data.rows.length} capabilities and ${data.steps.length} steps from the migration guide`);
}
