// Static workflow inventory. The checkout tool selects and parses YAML. This
// package interprets Actions semantics and relates pins across repositories.
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

const unique = items => [...new Set(items)].sort();
const array = value => Array.isArray(value) ? value : [];
const keys = value => value && typeof value === 'object' && !Array.isArray(value) ? Object.keys(value).sort() : [];
const has = (obj, key) => Object.hasOwn(obj ?? {}, key);
const record = (kind, id, data) => console.log(JSON.stringify({ type: 'record', kind, externalId: kind + ':' + id, data }));

function pin(ref) {
  if (ref.startsWith('./')) return 'local';
  if (ref.startsWith('docker://')) return /@sha256:[a-fA-F0-9]{64}$/.test(ref) ? 'docker-digest' : 'docker-tag';
  const version = ref.includes('@') ? ref.slice(ref.lastIndexOf('@') + 1) : '';
  if (/^[a-fA-F0-9]{40}$/.test(version)) return 'sha';
  return /^v?\d/.test(version) ? 'tag' : 'branch';
}

const floating = ref => !['sha', 'local', 'docker-digest'].includes(pin(ref));
function writtenRefs(text) {
  const refs = [];
  for (const [index, line] of text.split('\n').entries()) {
    const item = line.trimStart().replace(/^(- )+/, '').trimStart();
    if (!item.startsWith('uses:')) continue;
    const [value, ...notes] = item.slice(5).split(' #');
    const ref = value.trim().replace(/^['"]+|['"]+$/g, '');
    if (ref) refs.push({ ref, line: index + 1, comment: notes.join(' #').trim() });
  }
  return refs;
}

function enabled(value) {
  if (typeof value !== 'string') return value === true;
  const expr = value.trim().replace(/^\$\{\{|\}\}$/g, '').trim();
  return expr !== '' && expr !== 'false';
}

function cancels(value) {
  const group = value?.group;
  return typeof group === 'string' && enabled(value['cancel-in-progress']) &&
    ['github.ref', 'github.head_ref', 'pull_request.number', 'event.number', 'github.event.pull_request'].some(key => group.includes(key));
}

function skipped(cond) {
  if (typeof cond !== 'string') return cond === false;
  const expr = cond.replaceAll(' ', '').replace(/^\$\{\{|\}\}$/g, '');
  return expr === 'false' || /github\.(ref!='refs\/heads\/|ref_name!=')(main|master)'/.test(expr);
}

function hiddenFailures(id, job) {
  const failures = [];
  const at = 'jobs.' + id;
  const skip = ' (skipped on the default branch)';
  if (enabled(job?.['continue-on-error'])) failures.push(at);
  if (skipped(job?.if)) failures.push(at + skip);
  const steps = array(job?.steps);
  for (const [i, step] of steps.entries()) {
    const location = at + '.steps[' + i + ']';
    if (skipped(step?.if)) failures.push(location + skip);
    if (typeof step?.run === 'string' && /\|\| true|\|\| :|\|\| exit 0|set \+e/.test(step.run.replace(/\s+/g, ' '))) {
      failures.push(location + ' (the script swallows its exit status)');
    }
    if (!enabled(step?.['continue-on-error'])) continue;
    const later = JSON.stringify(steps.slice(i + 1));
    if (typeof step.id !== 'string' || !['outcome', 'conclusion'].some(field => later.includes('steps.' + step.id + '.' + field))) {
      failures.push(location);
    }
  }
  return failures;
}

function writes(value) {
  return value === 'write-all' ? ['*'] : keys(value).filter(key => value[key] === 'write');
}

function workflow({ path, doc, text, error }) {
  if (error) return { path, error };
  const isAction = /action\.ya?ml$/.test(path);
  const written = writtenRefs(text);
  const uses = [];
  function add(ref, at) {
    if (typeof ref !== 'string') return;
    const parts = ref.split('@')[0].split('/');
    const action = ref.startsWith('./') || ref.startsWith('docker://') || parts.length < 2 ? null : parts.slice(0, 2).join('/');
    const comment = written.find(item => item.ref === ref && item.comment)?.comment;
    uses.push({ ref, action, pin: pin(ref), at, ...(comment && { comment }) });
  }
  const jobs = isAction ? [] : keys(doc?.jobs);
  if (isAction) array(doc?.runs?.steps).forEach((step, i) => add(step?.uses, 'runs.steps[' + i + ']'));
  for (const id of jobs) {
    const job = doc.jobs[id];
    add(job?.uses, 'jobs.' + id);
    array(job?.steps).forEach((step, i) => add(step?.uses, 'jobs.' + id + '.steps[' + i + ']'));
  }
  const where = predicate => jobs.filter(id => predicate(doc.jobs[id]));
  const all = predicate => jobs.length > 0 && where(predicate).length === jobs.length;
  const on = has(doc, 'on') ? doc.on : doc?.true;
  let triggers = keys(on);
  if (typeof on === 'string') triggers = [on];
  if (Array.isArray(on)) triggers = on.filter(trigger => typeof trigger === 'string');
  const topPermissions = has(doc, 'permissions');
  return {
    path, type: isAction ? 'action' : 'workflow', name: typeof doc?.name === 'string' ? doc.name : path, triggers,
    riskyTriggers: triggers.filter(event => ['pull_request_target', 'workflow_run', 'issue_comment'].includes(event)),
    topPermissions, topWriteScopes: writes(doc?.permissions), jobs: jobs.length,
    jobsWithoutTimeout: where(job => !has(job, 'timeout-minutes') && !has(job, 'uses')),
    jobsWithoutPermissions: topPermissions ? [] : where(job => !has(job, 'permissions')),
    jobsWithWrite: where(job => writes(has(job, 'permissions') ? job.permissions : doc.permissions).length > 0),
    concurrency: has(doc, 'concurrency') || all(job => has(job, 'concurrency')),
    cancelsSuperseded: cancels(doc?.concurrency) || all(job => cancels(job?.concurrency)),
    hiddenFailures: jobs.flatMap(id => hiddenFailures(id, doc.jobs[id])),
    uses, unpinned: unique(uses.map(use => use.ref).filter(floating)),
    unpinnedAt: written.filter(item => floating(item.ref)).map(item => item.ref + ' at line ' + item.line),
    actions: unique(uses.map(use => use.action).filter(Boolean)),
  };
}

// Prefer a version comment matching the tag, then a SHA on this exact action path.
function hint(ref, pinned) {
  if (!ref.includes('@') || !pinned.length) return ref;
  const path = ref.slice(0, ref.lastIndexOf('@'));
  const tag = ref.slice(path.length + 1);
  const score = p => 4 * Number(p.comment === tag || p.comment?.startsWith(tag + '.') === true) +
    2 * Number(p.path === path) + Number(Boolean(p.comment));
  const compare = (a, b) => Number(a > b) - Number(a < b);
  const [best] = [...pinned].sort((a, b) => score(b) - score(a) || compare(a.path, b.path) ||
    compare(a.comment ?? '', b.comment ?? '') || compare(b.sha, a.sha));
  return ref + ', pinned elsewhere as ' + path + '@' + best.sha + (best.comment ? ' # ' + best.comment : '');
}

function action(name, uses) {
  const refs = unique(uses.map(use => use.ref));
  const pinned = uses.filter(use => use.pin === 'sha');
  const shaPins = unique(pinned.map(({ ref, comment }) => ref + (comment ? ' # ' + comment : '')));
  shaPins.sort((a, b) => Number(b.includes(' # ')) - Number(a.includes(' # ')));
  const candidates = pinned.map(({ ref, comment }) => ({
    path: ref.slice(0, ref.lastIndexOf('@')), sha: ref.slice(ref.lastIndexOf('@') + 1), comment,
  }));
  return {
    name, owner: name.split('/')[0], refs, usedBy: unique(uses.map(use => use.path)), pins: unique(uses.map(use => use.pin)),
    shaPins, pinHints: refs.filter(ref => pin(ref) !== 'sha').map(ref => hint(ref, candidates)),
  };
}

const args = process.argv.slice(2);
if (args.length && (args.length !== 2 || args[0] !== '--json')) throw new Error('Usage: node measure.mjs [--json CONFIG]');
const { workflows: globs = ['.github/workflows/*.y*ml', 'actions/*/action.y*ml'] } = JSON.parse(args[1] ?? '{}');
const dir = process.env.SEIKIKA_CONNECTORS_DIR;
const sibling = dir && join(dir, process.platform === 'win32' ? 'seikika-facts.exe' : 'seikika-facts');
const tool = sibling && existsSync(sibling) ? sibling : 'seikika-facts';
const rows = execFileSync(tool, ['select', '--json', JSON.stringify({ globs, yaml: true })],
  { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
const actions = new Map();
for (const line of rows.split('\n').filter(Boolean)) {
  const data = workflow(JSON.parse(line));
  record('workflow', data.path, data);
  for (const use of data.uses ?? []) {
    if (!use.action) continue;
    if (!actions.has(use.action)) actions.set(use.action, []);
    actions.get(use.action).push({ ...use, path: data.path });
  }
}
for (const name of [...actions.keys()].sort()) record('action-ref', name, action(name, actions.get(name)));
