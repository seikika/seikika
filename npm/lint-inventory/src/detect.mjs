// Static facts about one front-end package (a "lint unit") inside one project checkout.
// Everything here reads files only: nothing is installed or executed, so it is safe to run over
// a fleet of sparse mirrors.
import path from 'node:path';
import { ancestors, exists, join, read, readJson } from './files.mjs';

/** Dependencies that make a package a front-end package. */
export const FRONTEND_DEPS = [
  'react', 'react-dom', 'preact', 'vue', 'svelte', '@angular/core', 'solid-js', 'lit', 'jquery',
  'next', 'nuxt', 'astro', '@remix-run/react', '@sveltejs/kit', 'vite', 'webpack', 'rollup',
  'rolldown', 'parcel', 'expo', 'react-native',
];

export const ESLINT_FLAT = ['eslint.config.js', 'eslint.config.mjs', 'eslint.config.cjs', 'eslint.config.ts', 'eslint.config.mts', 'eslint.config.cts'];
export const ESLINT_LEGACY = ['.eslintrc', '.eslintrc.json', '.eslintrc.js', '.eslintrc.cjs', '.eslintrc.yaml', '.eslintrc.yml'];
export const BIOME = ['biome.json', 'biome.jsonc'];
export const OXLINT = ['.oxlintrc.json', 'oxlint.config.ts', 'oxlint.json'];

const ENGINE_PACKAGES = { eslint: 'eslint', biome: '@biomejs/biome', oxlint: 'oxlint' };

/** A command line that runs a JavaScript linter, directly or through a package script. */
export const LINT_COMMAND =
  /\b(?:eslint(?!-)|biome\s+(?:ci|check|lint)|oxlint|lint-staged|(?:npm|pnpm|yarn|bun)\s+(?:run\s+|exec\s+)?lint(?::[\w-]+)?|turbo\s+(?:run\s+)?lint|nx\s+(?:run-many|affected)\b[^\n]*\blint)\b/;

function allDeps(pkg) {
  return { ...(pkg?.peerDependencies ?? {}), ...(pkg?.devDependencies ?? {}), ...(pkg?.optionalDependencies ?? {}), ...(pkg?.dependencies ?? {}) };
}

/** The lowest major version a semver range admits, or null. */
export function minMajor(range) {
  const m = typeof range === 'string' ? range.match(/(\d+)(?:\.\d+)?/) : null;
  return m ? Number(m[1]) : null;
}

/**
 * Analyse one unit.
 * @param {string} projectRoot absolute path of the project checkout
 * @param {string} unit unit directory relative to the project ("" for the root)
 * @param {object} ctx project-level facts: CI, hooks, agent docs
 */
export function analyseUnit(projectRoot, unit, ctx) {
  const pkg = readJson(path.join(projectRoot, unit, 'package.json')) ?? {};
  const deps = allDeps(pkg);
  const frontendSignals = FRONTEND_DEPS.filter((d) => d in deps);

  // Linters may be installed in the unit or hoisted to an enclosing workspace root.
  const installed = {};
  for (const dir of ancestors(unit)) {
    const p = dir === unit ? pkg : readJson(path.join(projectRoot, dir, 'package.json'));
    if (!p) continue;
    const d = allDeps(p);
    for (const [engine, name] of Object.entries(ENGINE_PACKAGES)) {
      if (!(engine in installed) && name in d) installed[engine] = { range: d[name], at: join(dir) };
    }
  }

  const config = findConfig(projectRoot, unit, pkg);
  const engine = config.engine ?? Object.keys(installed)[0] ?? 'none';
  const configText = config.path ? read(path.join(projectRoot, config.path)) ?? '' : '';
  const facts = configFacts(configText, config.format);
  const scripts = lintScripts(projectRoot, unit, pkg);
  const ci = ciCoverage(unit, pkg, scripts, ctx);
  const linterRange = installed[engine]?.range ?? null;

  return {
    path: join(unit),
    name: typeof pkg.name === 'string' ? pkg.name : '',
    frontend: frontendSignals.length > 0,
    frontendSignals,
    engine,
    installed: Object.fromEntries(Object.entries(installed).map(([k, v]) => [k, v.range])),
    linterInstalled: engine !== 'none' && engine in installed,
    linterMajor: minMajor(linterRange),
    config: config.path ?? null,
    configFormat: config.format,
    configured: Boolean(config.path),
    configImports: facts.configImports,
    rulesOn: facts.rulesOn,
    rulesOff: facts.rulesOff,
    lintScript: scripts[0] ?? null,
    ci: ci.systems,
    ciLints: ci.lints,
    ciBlocking: ci.blocking,
    ciEvidence: ci.evidence,
    hook: ctx.hooks.tool,
    hookLints: ctx.hooks.lints,
    agentDocs: ctx.agentDocs.files,
    agentDocsNameLint: ctx.agentDocs.namesLint,
  };
}

function findConfig(projectRoot, unit, pkg) {
  for (const dir of ancestors(unit)) {
    const at = (name) => exists(path.join(projectRoot, dir, name)) && join(dir, name);
    for (const name of ESLINT_FLAT) if (at(name)) return { path: at(name), format: 'eslint-flat', engine: 'eslint' };
    for (const name of OXLINT) if (at(name)) return { path: at(name), format: 'oxlint', engine: 'oxlint' };
    for (const name of BIOME) if (at(name)) return { path: at(name), format: 'biome', engine: 'biome' };
    for (const name of ESLINT_LEGACY) if (at(name)) return { path: at(name), format: 'eslintrc', engine: 'eslint' };
    const p = dir === unit ? pkg : readJson(path.join(projectRoot, dir, 'package.json'));
    if (p && p.eslintConfig) return { path: join(dir, 'package.json'), format: 'eslintrc', engine: 'eslint' };
    // Legacy configs with root: true, and flat configs, stop the search at their directory.
  }
  return { path: null, format: 'none', engine: null };
}

/**
 * What the config pulls in and which rules it sets, read statically from its text: imported or
 * extended packages (flat-config imports, eslintrc `extends`/`plugins`, Oxlint `jsPlugins`, Biome
 * `extends`), and every quoted rule id given a level. Policy (which packages and rules the
 * organization requires) is the caller's: this only reports what is written.
 */
export function configFacts(text, format) {
  const imports = new Set();
  for (const m of text.matchAll(/(?:\bfrom\s+|\bimport\s*\(\s*|\brequire\s*\(\s*)['"]([^'"]+)['"]/g)) imports.add(packageName(m[1]));
  if (format !== 'eslint-flat') {
    const json = parseLoose(text);
    const lists = [json?.extends, json?.plugins, json?.jsPlugins].flat().filter((x) => typeof x === 'string');
    // eslintrc names presets (`eslint:recommended`, `plugin:react/recommended`); keep the package part.
    for (const item of lists) imports.add(item.includes(':') && !item.startsWith('plugin:') ? item : packageName(item.replace(/^plugin:/, '')));
  }
  const rulesOn = new Set();
  const rulesOff = new Set();
  for (const m of text.matchAll(/['"]((?:@[\w-]+\/)?[\w-]+(?:\/[\w-]+)?)['"]\s*:\s*(?:\[\s*)?['"]?(off|warn|error|0|1|2)\b/g)) {
    (m[2] === 'off' || m[2] === '0' ? rulesOff : rulesOn).add(m[1]);
  }
  const relative = (x) => x.startsWith('.') || x.startsWith('/');
  return {
    configImports: [...imports].filter((x) => x && !relative(x)).sort(),
    rulesOn: [...rulesOn].filter((r) => !rulesOff.has(r)).sort(),
    rulesOff: [...rulesOff].sort(),
  };
}

/** `@scope/name/sub` → `@scope/name`; `name/sub` → `name`; `node:fs` stays. */
function packageName(spec) {
  const parts = spec.split('/');
  return spec.startsWith('@') ? parts.slice(0, 2).join('/') : parts[0];
}

function parseLoose(text) {
  try {
    return JSON.parse(text.replace(/^\s*\/\/.*$/gm, ''));
  } catch {
    return null;
  }
}

/** Package scripts, in the unit or an enclosing workspace root, that run a linter. */
function lintScripts(projectRoot, unit, pkg) {
  const out = [];
  for (const dir of ancestors(unit)) {
    const p = dir === unit ? pkg : readJson(path.join(projectRoot, dir, 'package.json'));
    for (const [name, body] of Object.entries(p?.scripts ?? {})) {
      if (typeof body === 'string' && LINT_COMMAND.test(body)) out.push(join(dir, `package.json#${name}`));
    }
  }
  return out;
}

/**
 * Whether a CI definition runs the linter over this unit. Declared, not measured: a CI artifact
 * that lists the unit's files is the stronger evidence, and the scorecard prefers it.
 */
function ciCoverage(unit, pkg, scripts, ctx) {
  const systems = ctx.ci.map((c) => c.system).filter((s, i, a) => a.indexOf(s) === i);
  const evidence = [];
  let blocking = null;
  for (const c of ctx.ci) {
    for (const hit of c.hits) {
      if (!coversUnit(hit.line, unit, pkg, scripts, ctx)) continue;
      evidence.push(`${c.file}:${hit.lineNo}: ${hit.line.trim()}`);
      blocking = (blocking ?? false) || !hit.allowFailure;
    }
  }
  return { systems, lints: evidence.length > 0, blocking, evidence };
}

function coversUnit(line, unit, pkg, scripts, ctx) {
  if (/ci-components\/eslint@/.test(line)) return true; // the shared component lints the whole project
  const filter = line.match(/(?:--filter|-F)[= ](?:\.\/)?([\w@./-]+)|cd\s+([\w./-]+)/);
  if (filter) {
    const target = (filter[1] ?? filter[2]).replace(/\/$/, '');
    return target === unit || target === pkg.name || unit.startsWith(`${target}/`);
  }
  if (/turbo\s+(?:run\s+)?lint|(?:pnpm|npm|yarn)\s+(?:-r|--recursive|run\s+-r|-ws|--workspaces)/.test(line)) {
    return Boolean(pkg.scripts && Object.values(pkg.scripts).some((s) => LINT_COMMAND.test(String(s))));
  }
  // A root command (`npm run lint`, `eslint .`) covers units whose lint script or config lives at the root.
  return unit === '' || scripts.some((s) => s.startsWith('package.json#')) || ctx.rootConfigCovers(unit);
}
