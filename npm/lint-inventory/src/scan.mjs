// Scan one project checkout, or a fleet mirror of many, and return connector records.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BIOME, ESLINT_FLAT, ESLINT_LEGACY, OXLINT, analyseUnit } from './detect.mjs';
import { exists, readJson, toPosix, walk } from './files.mjs';
import { byUnit, parseReport } from './measured.mjs';
import { agentDocs, bulkSuppressions, ciDefinitions, hooks, units } from './project.mjs';

/**
 * A checkout's project path, so a repository's own report names its units as the fleet report
 * does: GitLab CI's CI_PROJECT_PATH, GitHub Actions' GITHUB_REPOSITORY, else the path of the
 * `origin` remote (`git@host:group/sub/name.git` or `https://host/group/sub/name`), else ".".
 */
export function projectPath(root) {
  const fromEnv = process.env.CI_PROJECT_PATH || process.env.GITHUB_REPOSITORY;
  if (fromEnv) return fromEnv;
  try {
    const url = execFileSync('git', ['remote', 'get-url', 'origin'], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const m = url.match(/^(?:[\w.+-]+:\/\/[^/]+\/|[^@\s]+@[^:\s]+:)(.+?)(?:\.git)?\/?$/);
    if (m) return m[1];
  } catch {
    // not a git checkout, or no origin
  }
  return '.';
}

/** The projects in a fleet mirror: every directory holding a `.fleet.json`. */
export function fleetProjects(root) {
  // Group and project names such as `build` or `dist` are real namespaces in a mirror, so only
  // installed and evidence trees are skipped here.
  const skip = new Set(['node_modules', '.git', '.fleet']);
  return walk(root, (name) => name === '.fleet.json', skip).map((f) => path.posix.dirname(f));
}

/**
 * Scan a fleet mirror. Each project directory holds `.fleet.json`, written by the mirror step:
 * {id, path, revision, defaultBranch, webUrl, status, error, artifacts: [{file, job, revision}],
 * artifactError, central: {file, revision}}. `artifactError` says why no artifact was read; the
 * files were still mirrored.
 */
export function scanFleet(root) {
  const records = [];
  for (const dir of fleetProjects(root)) {
    const meta = readJson(path.join(root, dir, '.fleet.json')) ?? {};
    records.push(...scanProject(path.join(root, dir), { ...meta, path: meta.path ?? dir }, {}));
  }
  return records;
}

/**
 * Scan one project checkout.
 * @param {object} meta project identity and evidence locations (from .fleet.json, or defaults)
 * @param {object} opts {run: boolean}: run each unit's installed linter for measured results
 */
export function scanProject(root, meta, opts) {
  const projectPath = meta.path ?? '.';
  const projectId = meta.id ?? projectPath;
  const status = meta.status ?? 'mirrored';
  const project = {
    id: projectId,
    path: projectPath,
    namespace: projectPath.includes('/') ? projectPath.split('/').slice(0, -1).join('/') : '',
    revision: meta.revision ?? null,
    defaultBranch: meta.defaultBranch ?? null,
    webUrl: meta.webUrl ?? null,
    status,
    error: meta.error ?? null,
    units: 0,
    frontendUnits: 0,
    evidence: [],
  };
  if (status !== 'mirrored') return [record('lint-project', `project:${projectId}`, project)];

  const dirs = units(root);
  const ctx = {
    ci: ciDefinitions(root),
    hooks: hooks(root),
    agentDocs: agentDocs(root),
    rootConfigCovers: () => false,
  };
  const rootUnit = analyseUnit(root, '', ctx);
  ctx.rootConfigCovers = (unit) => rootUnit.configured && unit !== '' && !hasOwnConfig(root, unit);

  // Measured evidence, strongest first: the project's own CI on the default branch, then the
  // organization's central scan, then a local run. The first source that covers a unit wins.
  const sources = [];
  for (const a of meta.artifacts ?? []) sources.push({ kind: 'ci', ...a, text: readText(root, a.file) });
  if (meta.central) sources.push({ kind: 'central', ...meta.central, text: readText(root, meta.central.file) });
  if (meta.centralError) project.evidence.push(`central: ${meta.centralError}`);
  if (meta.artifactError) project.evidence.push(`artifacts: ${meta.artifactError}`);
  if (opts.run) sources.push(...localRuns(root, dirs));
  const measured = new Map();
  for (const s of sources) {
    if (s.text === null) {
      project.evidence.push(`${s.kind}: ${s.file} unreadable`);
      continue;
    }
    const report = parseReport(s.text, projectPath === '.' ? null : projectPath, s.base ?? '', toPosix(path.resolve(root)));
    project.evidence.push(`${s.kind}: ${s.file} (${report.format}, ${report.files.length} files${s.job ? `, job ${s.job}` : ''})`);
    for (const [u, m] of byUnit(report, dirs, s.base ?? '')) {
      if (!measured.has(u)) measured.set(u, { ...m, by: s.kind, tool: report.format, revision: s.revision ?? meta.revision ?? null, file: s.file, command: s.command ?? null });
    }
  }

  const out = [];
  for (const dir of dirs) {
    const unit = dir === '' ? rootUnit : analyseUnit(root, dir, ctx);
    const bulk = bulkSuppressions(root, dir);
    const m = measured.get(dir) ?? null;
    project.units += 1;
    if (unit.frontend) project.frontendUnits += 1;
    out.push(
      record('lint-unit', `unit:${projectPath}:${unit.path}`, {
        ...unit,
        project: projectPath,
        projectId,
        namespace: project.namespace,
        revision: project.revision,
        bulkSuppressed: bulk.count,
        bulkSuppressionsFile: bulk.file,
        bulkRules: Object.entries(bulk.rules).map(([r, n]) => `${r}: ${n}`),
        measuredBy: m ? m.by : 'none',
        measureError: m ? null : meta.centralError ?? meta.artifactError ?? null,
        measuredTool: m ? m.tool : null,
        measuredFile: m ? m.file : null,
        measuredCommand: m ? m.command : null,
        measuredRevision: m ? m.revision : null,
        measuredCurrent: m ? m.revision === null || project.revision === null || m.revision === project.revision : null,
        measuredFiles: m ? m.files : 0,
        errors: m ? m.errors : null,
        warnings: m ? m.warnings : null,
        inlineSuppressed: m ? m.suppressed : null,
        topRules: m ? Object.entries(m.rules).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([r, n]) => `${r}: ${n}`) : [],
      }),
    );
  }
  return [record('lint-project', `project:${projectId}`, project), ...out];
}

function hasOwnConfig(root, unit) {
  return [...ESLINT_FLAT, ...ESLINT_LEGACY, ...BIOME, ...OXLINT]
    .some((f) => exists(path.join(root, unit, f)));
}

function readText(root, file) {
  try {
    return fs.readFileSync(path.join(root, file), 'utf8');
  } catch {
    return null;
  }
}

/** Run ESLint where it is installed, once per directory with a flat config, as a developer would. */
function localRuns(root, dirs) {
  const out = [];
  const configDirs = new Set();
  for (const dir of dirs) {
    for (const f of ['eslint.config.js', 'eslint.config.mjs', 'eslint.config.cjs', 'eslint.config.ts']) {
      if (exists(path.join(root, dir, f))) configDirs.add(dir);
    }
  }
  for (const dir of [...configDirs].sort()) {
    const bin = findBin(root, dir, 'eslint');
    if (!bin) continue;
    const cwd = path.join(root, dir);
    const args = ['--format', 'json', '.'];
    let text;
    try {
      text = execFileSync(bin, args, { cwd, encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (error) {
      text = typeof error.stdout === 'string' && error.stdout.trim().startsWith('[') ? error.stdout : null;
    }
    const command = `cd ${dir || '.'} && ${toPosix(path.relative(cwd, bin))} ${args.join(' ')}`;
    out.push({ kind: 'local', file: `${dir || '.'}: eslint --format json`, text, command });
  }
  return out;
}

function findBin(root, dir, name) {
  let d = path.join(root, dir);
  const stop = path.resolve(root, '..');
  while (d !== stop && d !== path.dirname(d)) {
    const bin = path.join(d, 'node_modules', '.bin', name);
    if (exists(bin) || fs.existsSync(bin)) return bin;
    d = path.dirname(d);
  }
  return null;
}

function record(kind, externalId, data) {
  return { type: 'record', kind, externalId, data };
}
