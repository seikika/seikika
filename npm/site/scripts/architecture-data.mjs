// Measure the checkout for the maintainer explainer (src/components/explainers/CoreExplorer.vue).
// src/data/architecture.json says what each part does and which code a capability has to itself.
// Everything countable comes from the code: which crates are in the core, how large each part is, and
// which programs and packages exist. The build fails when the two disagree, so a crate or server module
// that nobody placed cannot leave the published diagram out of date.
//   node npm/site/scripts/architecture-data.mjs            write .generated/architecture.json
//   node npm/site/scripts/architecture-data.mjs --check    check only
import { execFileSync } from 'node:child_process';
import { existsSync, globSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const API = 'seikika-api';
const lines = file => readFileSync(file, 'utf8').split('\n').length - 1;
const isTest = file => /(^|\/)tests?(\/|\.rs$)/.test(file);

/** What a portal shows beside its catalog. It is in the crate that serves a portal, and not in the core. */
const CAPABILITIES = 'crates/seikika-serve/src/capabilities';

/** The crates a served portal needs whatever it shows: the program that serves it and all it depends on,
 * without test dependencies. */
export function coreCrates(packages, root = 'seikika-serve') {
  const byName = new Map(packages.map(p => [p.name, p]));
  if (!byName.has(root)) throw new Error(`the workspace has no ${root}`);
  const core = new Set([root]);
  for (const name of core) {
    for (const dep of byName.get(name).dependencies) {
      if (dep.kind === 'dev' || !byName.has(dep.name)) continue;
      if (dep.name === root) throw new Error(`${name} depends on ${root}, which has the capabilities`);
      core.add(dep.name);
    }
  }
  return [...core].sort();
}

/** Each part with the code it owns. Every core crate, and every module of the server, has exactly one part. */
export function placeCore(parts, core, modules) {
  const place = (kind, names, claims) => {
    const seen = new Map();
    for (const part of parts) {
      for (const name of claims(part)) {
        if (!names.includes(name)) throw new Error(`architecture.json: part "${part.id}" names the ${kind} ${name}, which is not in the core`);
        if (seen.has(name)) throw new Error(`architecture.json: the ${kind} ${name} is in "${seen.get(name)}" and in "${part.id}"`);
        seen.set(name, part.id);
      }
    }
    const missing = names.filter(name => !seen.has(name));
    if (missing.length) {
      throw new Error(`architecture.json: no part has the ${kind} ${missing.join(', ')}. ` +
        'Put it in the part it belongs to, or move it to a connector or surface if it knows one product.');
    }
  };
  place('crate', core.filter(name => name !== API), part => part.crates ?? []);
  place('server module', modules, part => part.api ?? []);
}

/** The capabilities that the crate around them can name: none, because it may only ask for the list. */
export function openCapabilities(source) {
  return [...source.matchAll(/^\s*pub(?:\([^)]*\))?\s+(?:mod|use)\s+([^;{]+)/gm)].map(m => m[1].trim());
}

/** What a rule of the design forbids: a connector, a surface or the command line inside the core. */
export function checkBoundary(core) {
  const inside = core.filter(name => /^seikika-(connector|surface|cli)(-|$)/.test(name));
  if (inside.length) throw new Error(`the core links ${inside.join(', ')}: connectors, surfaces and the command line are programs of their own`);
}

function measure(repo) {
  const authored = JSON.parse(readFileSync(join(repo, 'npm/site/src/data/architecture.json'), 'utf8'));
  const { packages } = JSON.parse(execFileSync('cargo', ['metadata', '--no-deps', '--offline', '--format-version', '1'],
    { cwd: repo, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'inherit'] }));
  const core = coreCrates(packages);
  checkBoundary(core);
  const open = openCapabilities(readFileSync(join(repo, CAPABILITIES, 'mod.rs'), 'utf8'));
  if (open.length) throw new Error(`${CAPABILITIES}/mod.rs opens ${open.join(', ')} to the server: keep each capability private`);

  const rust = glob => globSync(glob, { cwd: repo }).map(f => f.replaceAll('\\', '/')).filter(f => !isTest(f));
  const apiSrc = `crates/${API}/src`;
  const modules = [...new Set(rust(`${apiSrc}/**/*.rs`)
    .map(f => relative(apiSrc, f).replaceAll('\\', '/').split('/')[0].replace(/\.rs$/, '')))].sort();
  placeCore(authored.parts, core, modules);

  const sum = files => [...new Set(files)].reduce((n, f) => n + lines(join(repo, f)), 0);
  /** A crate without the capabilities, a package or example, a file, or a module that is `name.rs`, `name/`, or both. */
  const filesAt = path => {
    const at = join(repo, path);
    const found = path.endsWith('.rs') || path.endsWith('.yaml') ? (existsSync(at) ? [path] : [])
      : path.startsWith('crates/') && !path.includes('/src/') ? rust(`${path}/src/**/*.rs`).filter(f => !f.startsWith(`${CAPABILITIES}/`))
        : path.startsWith('crates/') ? [...rust(`${path}/**/*.rs`), ...(existsSync(at + '.rs') ? [path + '.rs'] : [])]
          : globSync([`${path}/seikika-package.yaml`, `${path}/fragments/*.yaml`, `${path}/*/seikika-package.yaml`, `${path}/*/fragments/*.yaml`], { cwd: repo });
    if (!found.length) throw new Error(`architecture.json: ${path} has no code. It was moved or removed`);
    return found;
  };
  const count = paths => sum(paths.flatMap(filesAt));

  const manifests = globSync('packages/**/seikika-package.yaml', { cwd: repo }).map(f => f.replaceAll('\\', '/'))
    .filter(f => !f.includes('/tests/'));
  const packageSets = manifests.map(f => f.replace(/^packages\//, '').replace(/\/seikika-package\.yaml$/, '')).sort();
  const connectors = packages.filter(p => /^seikika-connector-/.test(p.name) && p.name !== 'seikika-connector-maintainer');
  const surfaces = packages.filter(p => /^seikika-surface-/.test(p.name));
  const programs = [...connectors, ...surfaces].map(p => ({ id: p.name, label: p.name.replace(/^seikika-(connector|surface)-/, ''),
    kind: p.name.includes('-surface-') ? 'surface' : 'connector', lines: count([`crates/${p.name}`]) }))
    .sort((a, b) => a.id.localeCompare(b.id));
  const programIds = new Set(programs.map(p => p.id));
  const partIds = new Set(authored.parts.map(p => p.id));
  const parts = authored.parts.map(({ id, label, does, crates = [], api = [] }) => ({
    id, label, does, lines: count([...crates.map(c => `crates/${c}`), ...api.map(m => `${apiSrc}/${m}`)]),
  }));
  const capabilities = authored.capabilities.map(c => {
    for (const id of c.uses) if (!partIds.has(id)) throw new Error(`architecture.json: "${c.id}" uses the unknown part ${id}`);
    if (!existsSync(join(repo, 'docs/design', c.design))) throw new Error(`architecture.json: docs/design/${c.design} does not exist`);
    // A program or package that carries several capabilities lights up for each. Its lines count once, where they belong.
    const used = [...new Set(c.programs.map(path => path.split('/')[1]))].filter(id => programIds.has(id));
    const settings = [...c.settings, ...(c.ruleIn ? [c.ruleIn] : [])];
    if (c.ruleIn) filesAt(c.ruleIn);
    return { id: c.id, label: c.label, design: c.design, summary: c.summary, uses: c.uses, programs: used,
      packages: packageSets.filter(name => settings.some(p => `packages/${name}/`.startsWith(`${p}/`))),
      lines: { core: count(c.core), programs: count(c.programs), settings: count(c.settings) } };
  });
  const total = parts.reduce((n, p) => n + p.lines, 0);
  if (total !== count(core.map(c => `crates/${c}`))) throw new Error('the parts do not add up to the core');
  const exceptions = authored.exceptions.map(e => ({ label: e.label, lines: count(e.paths) })).sort((a, b) => b.lines - a.lines);
  return { core: { crates: core.length, lines: total }, parts, capabilities, programs, packages: packageSets, exceptions };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const repo = fileURLToPath(new URL('../../../', import.meta.url));
  if (!statSync(join(repo, 'Cargo.toml')).isFile()) throw new Error('run this from a Seikika checkout');
  const data = measure(repo);
  if (!process.argv.includes('--check')) {
    mkdirSync(join(repo, 'npm/site/.generated'), { recursive: true });
    writeFileSync(join(repo, 'npm/site/.generated/architecture.json'), JSON.stringify(data));
  }
  console.log(`architecture: ${data.core.crates} core crates in ${data.parts.length} parts, ${data.programs.length} programs, ${data.packages.length} packages`);
}
