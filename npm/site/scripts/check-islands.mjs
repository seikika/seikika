// Every interactive docs page has browser evidence (D01M93JVAV12TTB7CKM6G1D0P96): a component that
// a page under src/ hydrates with a `client:` directive (an island) must be listed in the
// `implementation` of a testing contract in .seikika/testing/contracts.yaml whose tests include
// the browser test of the built site. Child components are covered through their island.
//   node npm/site/scripts/check-islands.mjs          fail on an island no contract names
//   node npm/site/scripts/check-islands.mjs --list   print each island and its contract
import { globSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';

const BROWSER_TEST = 'npm/report-ui/scripts/docs-simulators.mjs';
const repo = fileURLToPath(new URL('../../../', import.meta.url));
const src = join(repo, 'npm/site/src');

/** Repository paths of the components hydrated in one Astro, MDX or Markdown page. */
function islands(file, text) {
  const imports = new Map([...text.matchAll(/import\s+(\w+)\s+from\s+['"]([^'"]+)['"]/g)].map((m) => [m[1], m[2]]));
  const found = new Set();
  for (const [, tag] of text.matchAll(/<([A-Z]\w*)\b[^>]*?\sclient:(?:load|idle|visible|media|only)\b/gs)) {
    const from = imports.get(tag);
    if (!from) throw new Error(`${relative(repo, file)}: <${tag}> is hydrated but not imported by name`);
    // A package import (`@seikika/ui/...`) is kept as written; a relative one becomes a repository path.
    found.add(from.startsWith('.') ? relative(repo, resolve(dirname(file), from)) : from);
  }
  return found;
}

const pages = globSync('**/*.{astro,mdx,md}', { cwd: src }).map((f) => join(src, f));
const hydrated = new Map();
for (const page of pages) {
  for (const island of islands(page, readFileSync(page, 'utf8'))) {
    hydrated.set(island, [...(hydrated.get(island) ?? []), relative(repo, page)]);
  }
}
const contracts = parse(readFileSync(join(repo, '.seikika/testing/contracts.yaml'), 'utf8'))
  .filter((c) => (c.tests ?? []).includes(BROWSER_TEST));
const missing = [];
for (const [island, where] of [...hydrated].sort()) {
  const contract = contracts.find((c) => (c.implementation ?? []).includes(island));
  if (process.argv.includes('--list')) console.log(`${island}\t${contract?.id ?? '-'}\t${where.join(', ')}`);
  if (!contract) missing.push(`${island} (hydrated in ${where.join(', ')})`);
}
if (!hydrated.size) throw new Error('found no hydrated islands: the scan is broken');
if (missing.length) {
  console.error(`every hydrated island is named in a testing contract: these are not, in a contract whose tests include ${BROWSER_TEST}:\n  ${missing.join('\n  ')}`);
  process.exit(1);
}
console.log(`every hydrated island is named in a testing contract (${hydrated.size} islands)`);
