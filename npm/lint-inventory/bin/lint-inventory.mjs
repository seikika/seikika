#!/usr/bin/env node
// lint-inventory: how a checkout, or a fleet mirror of many, uses JavaScript linters.
//
//   lint-inventory scan [DIR] [--fleet] [--run] [--project PATH] [--format ndjson|json]
//
// Prints one record per project (`lint-project`) and per package.json directory (`lint-unit`),
// as NDJSON connector records by default. It reads files only, unless --run is given, which runs
// each project's own installed ESLint with its own config and reads its JSON output. It reports
// what is written and measured; which linters, configs and rules are required is the caller's
// policy (the frontend-lint Seikika package, or your own script).
import path from 'node:path';
import { parseArgs } from 'node:util';
import { fleetProjects, projectPath, scanFleet, scanProject } from '../src/scan.mjs';

const USAGE = 'usage: lint-inventory scan [DIR] [--fleet] [--run] [--project PATH] [--format ndjson|json]';

function main(argv) {
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      fleet: { type: 'boolean', default: false },
      run: { type: 'boolean', default: false },
      project: { type: 'string' },
      format: { type: 'string', default: 'ndjson' },
      help: { type: 'boolean', short: 'h', default: false },
    },
  });
  const [command, dir = '.'] = positionals;
  if (values.help || command !== 'scan' || !['ndjson', 'json'].includes(values.format)) {
    process.stdout.write(`${USAGE}\n`);
    return values.help ? 0 : 2;
  }
  const root = path.resolve(dir);
  const fleet = values.fleet || fleetProjects(root).some((p) => p !== '.');
  const records = fleet ? scanFleet(root) : scanProject(root, { path: values.project ?? projectPath(root) }, { run: values.run });
  if (values.format === 'json') {
    const rows = records.map((r) => ({ externalId: r.externalId, kind: r.kind, ...r.data }));
    process.stdout.write(`${JSON.stringify(rows, null, 2)}\n`);
  } else {
    for (const r of records) process.stdout.write(`${JSON.stringify(r)}\n`);
  }
  return 0;
}

process.exitCode = main(process.argv.slice(2));
