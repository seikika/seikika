#!/usr/bin/env node
// Check the same CLI and MCP catalog the site renders. Always use a checkout
// build for the fingerprint, even when the site is rendering the stable channel.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { loadCliCatalog, REPO_ROOT, resolveSeikika } from '../src/lib/cli-describe.ts';

const snapshotPath = join(REPO_ROOT, 'npm/site/src/data/cli-catalog.fingerprint.json');
const mode = process.argv.includes('--write') ? 'write' : 'check';
const binary = resolveSeikika({ allowPath: false });
const { commands, mcpTools } = loadCliCatalog({ binary });
if (!commands.length) throw new Error('Empty CLI catalog');

// Leaf help alone cannot detect a command hidden from its parent.
const parents = new Map();
for (const { name, usage } of commands) {
  const path = [];
  for (const word of name.split(' ')) {
    const parent = path.join(' ');
    if (!parents.has(parent)) {
      const help = execFileSync(binary, [...path, '--help'], { cwd: REPO_ROOT, encoding: 'utf8' });
      parents.set(parent, new Set([...help.matchAll(/^ {2}(\S+)\s/gm)].map(match => match[1])));
    }
    if (!parents.get(parent).has(word)) throw new Error(`Missing ${word} in help for seikika ${parent}`);
    path.push(word);
  }
  if (!usage?.startsWith(`seikika ${name}`)) throw new Error(`Missing usage for ${name}`);
}

const catalog = {
  commands: commands.map(({ name, about, mcpTool, args, usage }) => ({
    name, about, mcpTool,
    args: args.map(({ name, long, positional }) => ({ name, long, positional })),
    usage,
  })),
  mcpTools,
};
const body = `${JSON.stringify(catalog, null, 2)}\n`;

if (mode === 'write') {
  mkdirSync(dirname(snapshotPath), { recursive: true });
  writeFileSync(snapshotPath, body);
  console.log(`wrote ${snapshotPath}`);
  process.exit(0);
}

if (!existsSync(snapshotPath)) {
  console.error(`missing ${snapshotPath}; run: pnpm generate:cli-docs`);
  process.exit(1);
}
const current = readFileSync(snapshotPath, 'utf8');
if (current !== body) {
  console.error(`${snapshotPath} is stale. Run: pnpm generate:cli-docs`);
  process.exit(1);
}
console.log(`${snapshotPath} is up to date`);
