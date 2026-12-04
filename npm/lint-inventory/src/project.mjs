// Project-level facts shared by every unit: CI definitions, git hooks, agent instruction files
// and bulk-suppression files.
import fs from 'node:fs';
import path from 'node:path';
import { ancestors, exists, join, read, readJson, under, walk } from './files.mjs';
import { LINT_COMMAND } from './detect.mjs';

/** CI definitions and the lines in them that run a linter. */
export function ciDefinitions(root) {
  const out = [];
  const gitlab = read(path.join(root, '.gitlab-ci.yml'));
  if (gitlab !== null) out.push({ system: 'gitlab', file: '.gitlab-ci.yml', hits: yamlHits(gitlab, 'allow_failure') });
  const jenkins = read(path.join(root, 'Jenkinsfile'));
  if (jenkins !== null) {
    out.push({
      system: 'jenkins',
      file: 'Jenkinsfile',
      hits: lines(jenkins)
        .filter((l) => LINT_COMMAND.test(l.line))
        .map((l) => ({ ...l, allowFailure: /\|\|\s*true|catchError|unstable/.test(l.line) })),
    });
  }
  const workflows = path.join(root, '.github', 'workflows');
  if (fs.existsSync(workflows)) {
    for (const file of fs.readdirSync(workflows).filter((f) => /\.ya?ml$/.test(f)).sort()) {
      const text = read(path.join(workflows, file)) ?? '';
      out.push({ system: 'github', file: `.github/workflows/${file}`, hits: yamlHits(text, 'continue-on-error') });
    }
  }
  return out;
}

function lines(text) {
  return text.split('\n').map((line, i) => ({ line, lineNo: i + 1 }));
}

/** Lint commands in a YAML CI file, each marked when its job may fail without failing the pipeline. */
function yamlHits(text, softKey) {
  const all = lines(text);
  const hits = [];
  for (const [i, l] of all.entries()) {
    const component = /component:\s*\S*ci-components\/eslint@/.test(l.line);
    if (!component && !LINT_COMMAND.test(l.line)) continue;
    if (/^\s*#/.test(l.line)) continue;
    hits.push({ ...l, allowFailure: softJob(all, i, softKey) });
  }
  return hits;
}

/** Whether the top-level job enclosing line `i` sets `softKey: true`. */
function softJob(all, i, softKey) {
  let start = i;
  while (start > 0 && !/^\S/.test(all[start].line)) start--;
  let end = i + 1;
  while (end < all.length && !/^\S/.test(all[end].line)) end++;
  const soft = new RegExp(`^\\s+${softKey}:\\s*true\\b`);
  return all.slice(start, end).some((l) => soft.test(l.line));
}

/** The pre-commit hook manager and whether its hook runs a linter. */
export function hooks(root) {
  const pkg = readJson(path.join(root, 'package.json')) ?? {};
  const lintStaged = lintStagedLints(root, pkg);
  const candidates = [
    ['husky', ['.husky/pre-commit']],
    ['lefthook', ['lefthook.yml', 'lefthook.yaml', '.lefthook.yml', '.lefthook.yaml']],
    ['pre-commit', ['.pre-commit-config.yaml']],
  ];
  for (const [tool, files] of candidates) {
    for (const file of files) {
      const text = read(path.join(root, file));
      if (text === null) continue;
      const lints = LINT_COMMAND.test(text) && (!/lint-staged/.test(text) || lintStaged);
      return { tool, file, lints };
    }
  }
  if (pkg['simple-git-hooks']?.['pre-commit']) {
    const text = String(pkg['simple-git-hooks']['pre-commit']);
    return { tool: 'simple-git-hooks', file: 'package.json', lints: LINT_COMMAND.test(text) && (!/lint-staged/.test(text) || lintStaged) };
  }
  return { tool: 'none', file: null, lints: false };
}

function lintStagedLints(root, pkg) {
  const texts = [JSON.stringify(pkg['lint-staged'] ?? '')];
  for (const f of ['.lintstagedrc', '.lintstagedrc.json', '.lintstagedrc.js', '.lintstagedrc.mjs', 'lint-staged.config.js', 'lint-staged.config.mjs']) {
    texts.push(read(path.join(root, f)) ?? '');
  }
  return texts.some((t) => /\b(eslint|biome|oxlint)\b/.test(t));
}

const AGENT_DOCS = ['AGENTS.md', 'CLAUDE.md', 'GEMINI.md', '.cursorrules', '.github/copilot-instructions.md'];

/** Agent instruction files at the project root, and whether any names the lint command. */
export function agentDocs(root) {
  const files = AGENT_DOCS.filter((f) => exists(path.join(root, f)));
  const namesLint = files.some((f) => LINT_COMMAND.test(read(path.join(root, f)) ?? ''));
  return { files, namesLint };
}

/** ESLint bulk suppressions (eslint-suppressions.json) that apply to files under `unit`. */
export function bulkSuppressions(root, unit) {
  for (const dir of ancestors(unit)) {
    const file = join(dir, 'eslint-suppressions.json');
    const data = readJson(path.join(root, file));
    if (!data || typeof data !== 'object') continue;
    let count = 0;
    const rules = {};
    for (const [rel, byRule] of Object.entries(data)) {
      const full = join(dir, rel);
      if (!under(full, unit)) continue;
      for (const [rule, v] of Object.entries(byRule ?? {})) {
        const n = Number(v?.count ?? 0);
        count += n;
        rules[rule] = (rules[rule] ?? 0) + n;
      }
    }
    return { file, count, rules };
  }
  return { file: null, count: 0, rules: {} };
}

/** Directories holding a package.json: the candidate lint units. */
export function units(root) {
  return walk(root, (name) => name === 'package.json').map((f) => path.posix.dirname(f).replace(/^\.$/, ''));
}
