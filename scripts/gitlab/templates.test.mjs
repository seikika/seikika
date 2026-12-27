// Backstage software templates run through the GitLab connector, against the real GitLab of harness.sh.
//   scripts/gitlab/harness.sh up
//   node --test scripts/gitlab/templates.test.mjs
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:http';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { before, after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { start, token as practice } from '../../examples/create-service/practice-github.mjs';
import { parseMessages } from '../github-emulate/messages.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
const binary = (host) => `${root}/target/debug/seikika-connector-${host}`;
const env = Object.fromEntries(readFileSync(execFileSync(`${root}/scripts/gitlab/harness.sh`, ['env'], { encoding: 'utf8' }).trim(), 'utf8')
  .trim().split('\n').map((line) => line.split(/=(.*)/s)));
const url = env.GITLAB_URL;
const host = new URL(url).host;
const top = `templates-${randomBytes(4).toString('hex')}`;
const org = `${top}/eng`;
let token = env.GITLAB_ROOT_TOKEN;
let commit;
/** Each published template has a directory of its own. */
let directory = 0;

const id = (path) => encodeURIComponent(path);

async function request(path, method = 'GET', body, key = env.GITLAB_ROOT_TOKEN) {
  const response = await fetch(`${url}/api/v4${path}`, {
    method, headers: { 'PRIVATE-TOKEN': key, 'Content-Type': 'application/json' }, body: body && JSON.stringify(body),
  });
  const text = await response.text();
  return { status: response.status, body: text && response.headers.get('content-type')?.includes('json') ? JSON.parse(text) : text };
}

async function api(path, method, body) {
  const answer = await request(path, method, body);
  assert.ok(answer.status < 300, `${method ?? 'GET'} ${path}: HTTP ${answer.status} ${JSON.stringify(answer.body)}`);
  return answer.body;
}

/** What GitLab does in the background, such as protecting a new default branch. */
async function until(what, attempt) {
  for (let i = 0; i < 60; i++) {
    const found = await attempt();
    if (found) return found;
    await new Promise((ok) => setTimeout(ok, 250));
  }
  throw new Error(`timed out waiting for ${what}`);
}

before(async () => {
  const group = await api('/groups', 'POST', { name: top, path: top });
  await api('/groups', 'POST', { name: 'eng', path: 'eng', parent_id: group.id });
  await api('/groups', 'POST', { name: 'other', path: 'other', parent_id: group.id });
  const eng = await api(`/groups/${id(org)}`);
  // Nothing outside the group is within reach of the connector's own token.
  // Only an owner can make someone else an owner, as `ownerUsername` does.
  const expires = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  ({ token } = await api(`/groups/${eng.id}/access_tokens`, 'POST', { name: 'seikika', scopes: ['api'], access_level: 50, expires_at: expires }));
  const ann = await api('/users', 'POST', { username: `ann-${top}`, name: 'Ann', email: `ann-${top}@example.com`, force_random_password: true, skip_confirmation: true });
  await api(`/groups/${eng.id}/members`, 'POST', { user_id: ann.id, access_level: 30 });
  await api('/projects', 'POST', { name: 'templates', path: 'templates', namespace_id: eng.id });
  await api('/projects', 'POST', { name: 'infrastructure', path: 'infrastructure', namespace_id: eng.id });
  await send('infrastructure', { 'README.md': 'infra\n', 'apps/ledger.yaml': 'old\n', 'apps/same.yaml': 'same\n' });
});

after(async () => {
  await api(`/groups/${id(top)}`, 'DELETE');
});

/** Put files on the main branch of a project. */
async function send(project, files) {
  const path = `/projects/${id(`${org}/${project}`)}/repository`;
  const { body } = await request(`${path}/tree?recursive=true&per_page=100&ref=main`);
  const there = new Set(Array.isArray(body) ? body.map((e) => e.path) : []);
  const actions = Object.entries(files).map(([file, content]) => (
    { action: there.has(file) ? 'update' : 'create', file_path: file, content, execute_filemode: file.endsWith('.sh') }));
  return (await api(`${path}/commits`, 'POST', { branch: 'main', commit_message: 'files', actions })).id;
}

async function publish({ parameters, steps, output = {} }, files = {}) {
  const template = {
    apiVersion: 'scaffolder.backstage.io/v1beta3', kind: 'Template', metadata: { name: 'service' },
    spec: { type: 'service', owner: 'platform', parameters, steps, output },
  };
  directory += 1;
  const all = Object.entries({ 'template.yaml': JSON.stringify(template), ...files });
  commit = await send('templates', Object.fromEntries(all.map(([path, content]) => [`t${directory}/${path}`, content])));
}

async function connector(command, options = {}, { program = 'gitlab', ...more } = {}) {
  const templates = { create: { repository: `${org}/templates`, ref: 'main', template: `t${directory}/template.yaml`, ...options } };
  const config = { group: org, url, token, kinds: [], templates, ...more };
  const stdout = await new Promise((resolve, reject) => {
    const child = execFile(binary(program), { env: { SEIKIKA_CONNECTOR_CONFIG: JSON.stringify(config) }, timeout: 60_000 }, (error, output, stderr) => (
      error ? reject(new Error(stderr, { cause: error })) : resolve(output)));
    child.stdin.end(`${JSON.stringify({ type: 'command', command_id: 'cmd_1', ...command })}\n`);
  });
  return parseMessages(stdout);
}

async function act(command, inputs, extra = {}, options = {}, more = {}) {
  const messages = await connector({
    command, action: 'create', action_version: 'v1', entity: { id: 'template:create' },
    identity: { mode: 'service', principal: 'user:ann' }, inputs, ...extra,
  }, options, more);
  return { ...messages.at(-1), log: messages.filter((m) => m.type === 'log').map((m) => m.message) };
}

const confirmed = (preview) => ({ run_id: 'run_1', plan: preview.plan, confirmed_effects: preview.effects });

/** Preview, then confirm what the preview showed. */
async function both(inputs, options, more) {
  const preview = await act('preview', inputs, {}, options, more);
  assert.equal(preview.blockers, undefined, JSON.stringify(preview.blockers));
  const run = await act('run', inputs, confirmed(preview), options, more);
  assert.equal(run.status, 'succeeded', JSON.stringify(run));
  return { preview, run };
}

const tree = async (project, ref) =>
  Object.fromEntries((await api(`/projects/${id(project)}/repository/tree?recursive=true&per_page=100&ref=${ref}`)).filter((e) => e.type === 'blob').map((e) => [e.path, e.mode]));
const read = async (project, path, ref) => (await api(`/projects/${id(project)}/repository/files/${id(path)}/raw?ref=${ref}`));
const picker = { type: 'object', required: ['repoUrl'], properties: { repoUrl: { type: 'string', 'ui:field': 'RepoUrlPicker', 'ui:options': { allowedHosts: [host] } } } };
const repoUrl = '${{ parameters.repoUrl }}';
const infrastructure = `${host}?owner=${org}&repo=infrastructure`;

test('a template creates a project with its settings, as the preview said', async () => {
  await publish({
    parameters: [picker],
    steps: [
      { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', values: { name: '${{ (parameters.repoUrl | parseRepoUrl).repo }}' } } },
      { id: 'publish', action: 'publish:gitlab', input: {
        repoUrl, repoVisibility: 'private', defaultBranch: 'trunk', gitCommitMessage: 'Start', gitAuthorName: 'Ann', topics: ['java'],
        settings: { description: 'A ledger', squash_option: 'always' }, ownerUsername: `ann-${top}`,
        branches: [{ name: 'develop', create: true, protect: true, ref: 'trunk' }, { name: 'trunk', protect: true }],
        projectVariables: [{ key: 'REGION', value: 'eu' }, { key: 'KEY', value: 'hush-hush-hush', masked: true, protected: true }],
      } },
      { id: 'variable', action: 'gitlab:projectVariable:create', input: { repoUrl, projectId: '${{ steps.publish.output.projectId }}', key: 'EXTRA', value: '1', variableType: 'env_var' } },
      { id: 'issue', action: 'gitlab:issues:create', input: { repoUrl, projectId: '${{ steps.publish.output.projectId }}', title: 'Set up alerts', labels: 'ops,new' } },
      { id: 'register', action: 'catalog:register', input: { repoContentsUrl: '${{ steps.publish.output.repoContentsUrl }}', catalogInfoPath: '/catalog-info.yaml' } },
    ],
    output: { links: [{ title: 'Repository', url: '${{ steps.publish.output.remoteUrl }}' }, { title: 'Issue', url: '${{ steps.issue.output.issueUrl }}' }, { title: 'Service', entityRef: '${{ steps.register.output.entityRef }}' }] },
  }, {
    'skeleton/catalog-info.yaml': 'apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: ${{ values.name }}\nspec:\n  owner: a\n',
    'skeleton/start.sh': 'echo ${{ values.name }}\n',
  });
  const { preview, run } = await both({ repoUrl: 'ledger' });
  const project = `${org}/ledger`;
  assert.deepEqual(preview.effects.map((e) => [e.operation, e.resource]), [
    ['create', `gitlab:project/${project}`],
    ['grant', `gitlab:user/ann-${top}`],
    ['create', `gitlab:contents/${project}`],
    ['create', `gitlab:branch/${project}/develop`],
    ['update', `gitlab:branch-protection/${project}/develop`],
    ['update', `gitlab:branch-protection/${project}/trunk`],
    ['create', `gitlab:project-variable/${project}/REGION/*`],
    ['create', `gitlab:project-variable/${project}/KEY/*`],
    ['create', `gitlab:project-variable/${project}/EXTRA/*`],
    ['create', `gitlab:issue/${project}/issue`],
  ]);
  assert.ok(!JSON.stringify([preview, run]).includes('hush'), 'a masked value is shown');
  assert.deepEqual(run.outputs.links, [
    { title: 'Repository', url: `${url}/${project}` },
    { title: 'Issue', url: (await api(`/projects/${id(project)}/issues/1`)).web_url },
    { title: 'Service', entityRef: 'component:default/ledger' },
  ]);

  const made = await api(`/projects/${id(project)}`);
  assert.equal(run.outputs.repository, project);
  assert.equal(run.outputs.generatedId, `gitlab:generated/${made.id}`);
  assert.deepEqual(
    [made.default_branch, made.visibility, made.topics, made.description, made.squash_option],
    ['trunk', 'private', ['java'], 'A ledger', 'always'],
  );
  assert.deepEqual(await tree(project, 'trunk'), { '.seikika-template.json': '100644', 'catalog-info.yaml': '100644', 'start.sh': '100755' });
  assert.equal(await read(project, 'start.sh', 'trunk'), 'echo ledger\n');
  const [first] = await api(`/projects/${id(project)}/repository/commits?ref_name=trunk`);
  assert.match(first.message, /^Start\n\nSeikika-Run: run_1\nRequested-By: user:ann\n?$/);
  assert.equal(first.author_name, 'Ann');
  const variables = await api(`/projects/${id(project)}/variables`);
  assert.deepEqual(variables.map((v) => [v.key, v.value, v.masked, v.protected]).sort(), [
    ['EXTRA', '1', false, false], ['KEY', 'hush-hush-hush', true, true], ['REGION', 'eu', false, false],
  ]);
  await until('the protected branches', async () => (await api(`/projects/${id(project)}/protected_branches`)).map((b) => b.name).sort().join() === 'develop,trunk');
  const members = await api(`/projects/${id(project)}/members`);
  assert.deepEqual(members.map((m) => [m.username, m.access_level]), [[`ann-${top}`, 50]]);

  const again = await act('preview', { repoUrl: 'ledger' });
  assert.match(again.blockers.join(), /ledger already exists/);
  const profile = await act('preview', { repoUrl: 'gitlab-profile' });
  assert.match(profile.blockers.join(), /for the profile of all of/);

  const refreshed = await connector({ command: 'refresh', kind: 'generated-repository', external_ids: [run.outputs.generatedId] });
  const record = refreshed.find((m) => m.type === 'record');
  assert.deepEqual([record.kind, record.data.path, record.data.template.commit, record.data.values.repoUrl], ['generated-repository', project, commit, `${host}?owner=${id(org)}&repo=ledger`]);
  const all = await connector({ command: 'resync', kinds: ['repository-template', 'generated-repository'] });
  assert.deepEqual(all.filter((m) => m.type === 'record').map((m) => [m.kind, m.data.name]), [['repository-template', 'create'], ['generated-repository', 'ledger']]);
});

test('a merge request creates, changes and leaves out files', async () => {
  await publish({
    steps: [
      { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', targetPath: './out', values: {} } },
      { id: 'open', action: 'publish:gitlab:merge-request', input: {
        repoUrl: infrastructure, title: 'Add ledger', description: 'For the ledger', branchName: 'add-ledger', sourcePath: './out', targetPath: 'apps',
        labels: ['one', 'two'], removeSourceBranch: true, assignee: `ann-${top}`, reviewers: [`ann-${top}`, 'nobody-at-all'], commitAction: 'auto',
      } },
    ],
    output: { url: '${{ steps.open.output.mergeRequestUrl }}', path: '${{ steps.open.output.projectPath }}', to: '${{ steps.open.output.targetBranchName }}' },
  }, { 'skeleton/ledger.yaml': 'new\n', 'skeleton/same.yaml': 'same\n', 'skeleton/deploy.sh': 'echo\n' });
  const { preview, run } = await both({});
  const [effect] = preview.effects;
  assert.equal(effect.detail, `Open a merge request in ${org}/infrastructure from add-ledger to main with 1 new and 1 changed files`);
  assert.deepEqual([effect.after.files, effect.after.updated], [['apps/deploy.sh', 'apps/ledger.yaml'], ['apps/ledger.yaml']]);
  assert.deepEqual(preview.warnings, ['GitLab has no user nobody-at-all, so nobody is asked']);
  assert.deepEqual([run.outputs.path, run.outputs.to], [`${org}/infrastructure`, 'main']);
  const [opened] = await api(`/projects/${id(`${org}/infrastructure`)}/merge_requests?source_branch=add-ledger`);
  assert.equal(run.outputs.url, opened.web_url);
  assert.deepEqual(
    [opened.title, opened.description, opened.labels, opened.assignee.username, opened.reviewers.map((r) => r.username), opened.force_remove_source_branch],
    ['Add ledger', 'For the ledger', ['one', 'two'], `ann-${top}`, [`ann-${top}`], true],
  );
  assert.equal(await read(`${org}/infrastructure`, 'apps/ledger.yaml', 'add-ledger'), 'new\n');
  assert.equal((await tree(`${org}/infrastructure`, 'add-ledger'))['apps/deploy.sh'], '100755');
  const again = await act('preview', {});
  assert.match(again.blockers.join(), /already has a branch add-ledger/);
});

test('a push adds to a branch, and says so when there is nothing to add', async () => {
  const push = (input) => ({ id: 'push', action: 'gitlab:repo:push', input: { repoUrl: infrastructure, commitMessage: 'Push', ...input } });
  await publish({
    steps: [
      { id: 'write', action: 'fetch:template', input: { url: './skeleton', values: {} } },
      push({ branchName: 'feature/x' }),
    ],
    output: { commit: '${{ steps.push.output.commitHash }}' },
  }, { 'skeleton/pushed.txt': 'x\n' });
  const { run } = await both({});
  const files = await tree(`${org}/infrastructure`, 'feature%2Fx');
  assert.ok(files['pushed.txt'] && files['README.md'], JSON.stringify(files));
  const [last] = await api(`/projects/${id(`${org}/infrastructure`)}/repository/commits?ref_name=feature/x`);
  assert.equal(run.outputs.commit, last.id);
  const again = await both({});
  assert.deepEqual(again.preview.effects ?? [], []);
  assert.match(again.preview.warnings.join(), /already has these files on feature\/x/);

  // The second step cannot know in a preview what the first one leaves there.
  const twice = [push({ branchName: 'feature/y' }), { ...push({ branchName: 'feature/y' }), id: 'second' }];
  await publish({ steps: [{ id: 'write', action: 'fetch:template', input: { url: './skeleton', values: {} } }, ...twice] }, { 'skeleton/pushed.txt': 'x\n' });
  const { preview, run: second } = await both({});
  assert.equal(preview.effects.length, 2);
  assert.equal(second.effects.length, 1);
});

test('groups are made before the project that goes into them', async () => {
  await publish({
    steps: [
      { id: 'group', action: 'gitlab:group:ensureExists', input: { repoUrl: host, path: [org, { name: 'Pay ments', slug: 'payments' }, 'api'], description: 'Payments' } },
      { id: 'publish', action: 'publish:gitlab', input: { repoUrl: `${host}?owner=${org}/payments/api&repo=gateway`, sourcePath: false } },
    ],
    output: { group: '${{ steps.group.output.groupId }}', project: '${{ steps.publish.output.projectId }}' },
  });
  const { preview, run } = await both({});
  assert.deepEqual(preview.effects.map((e) => e.resource), [`gitlab:group/${org}/payments`, `gitlab:group/${org}/payments/api`, `gitlab:project/${org}/payments/api/gateway`]);
  const group = await api(`/groups/${id(`${org}/payments/api`)}`);
  assert.deepEqual([group.id, group.description], [run.outputs.group, 'Payments']);
  assert.equal((await api(`/groups/${id(`${org}/payments`)}`)).name, 'Pay ments');
  const project = await api(`/projects/${id(`${org}/payments/api/gateway`)}`);
  assert.deepEqual([project.id, project.empty_repo], [run.outputs.project, true]);
});

test('a template on GitHub publishes to GitLab', async () => {
  const checkout = mkdtempSync(join(tmpdir(), 'templates-'));
  const steps = [
    { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', values: {} } },
    { id: 'publish', action: 'publish:gitlab', input: { repoUrl } },
    { id: 'open', action: 'publish:gitlab:merge-request', input: { repoUrl: infrastructure, title: 'From GitHub', branchName: 'from-github', sourcePath: '.', targetPath: 'github' } },
  ];
  writeFileSync(join(checkout, 'template.yaml'), JSON.stringify({
    apiVersion: 'scaffolder.backstage.io/v1beta3', kind: 'Template', metadata: { name: 'service' }, spec: { type: 'service', parameters: { properties: { repoUrl: { type: 'string', 'ui:field': 'RepoUrlPicker' } } }, steps },
  }));
  mkdirSync(join(checkout, 'skeleton'));
  writeFileSync(join(checkout, 'skeleton/main.go'), 'package main\n');
  const github = await start(0, { repository: 'templates', directory: checkout });
  try {
    const entry = { repository: 'acme/templates', ref: 'v1.0.0', template: 'template.yaml' };
    const more = { program: 'github', org: 'acme', apiUrl: github.url, token: practice, inventory: false, gitlab: { url, token, group: org } };
    // The picker does not say which host it is for: the steps do.
    const { run } = await both({ repoUrl: 'from-github' }, entry, more);
    assert.equal(run.outputs.repository, `${org}/from-github`);
    assert.deepEqual(Object.keys(await tree(`${org}/from-github`, 'master')), ['.seikika-template.json', 'main.go']);
    assert.ok((await tree(`${org}/infrastructure`, 'from-github'))['github/main.go']);
    const command = { command: 'refresh', kind: 'generated-repository', external_ids: [run.outputs.generatedId, 'github:generated/999'] };
    const refreshed = await connector(command, entry, more);
    assert.deepEqual(refreshed.filter((m) => ['record', 'not_found'].includes(m.type)).map((m) => m.data?.path ?? m.externalId), [`${org}/from-github`, 'github:generated/999']);

    const without = await act('preview', { repoUrl: 'x' }, {}, entry, { ...more, gitlab: undefined });
    assert.match(without.blockers.join(), /give the connector access under `gitlab`/);
  } finally {
    await github.close();
    rmSync(checkout, { recursive: true });
  }
});

test('a pipeline is started, and no trigger token stays behind', async () => {
  const project = `${org}/infrastructure`;
  await send('infrastructure', { '.gitlab-ci.yml': 'job:\n  script: [echo]\n  rules: [{ if: $CI_PIPELINE_SOURCE == "trigger" }]\n' });
  const { id: number } = await api(`/projects/${id(project)}`);
  await publish({
    steps: [
      { id: 'start', action: 'gitlab:pipeline:trigger', input: { repoUrl: infrastructure, projectId: number, branch: 'main', tokenDescription: 'x', variables: { SIZE: 'big' } } },
      { id: 'apply', action: 'acme:provision', input: { size: 'big', password: '${{ secrets.DB }}' } },
    ],
    output: { url: '${{ steps.start.output.pipelineUrl }}' },
  });
  const options = { actions: { 'acme:provision': { pipeline: `${project}@main` } }, secrets: { DB: 'hunter2hunter2' } };
  const { preview, run } = await both({}, options);
  assert.equal(preview.effects[1].detail, `Start a pipeline of ${project} for acme:provision`);
  assert.ok(!JSON.stringify([preview, run]).includes('hunter2'));
  const started = await api(`/projects/${id(project)}/pipelines?source=trigger`);
  assert.equal(started.length, 2);
  assert.equal(run.outputs.url, started[1].web_url);
  const variables = Object.fromEntries((await api(`/projects/${id(project)}/pipelines/${started[0].id}/variables`)).map((v) => [v.key, v.value]));
  assert.equal(variables.SEIKIKA_ACTION, 'acme:provision');
  assert.deepEqual(JSON.parse(variables.SEIKIKA_INPUT), { size: 'big', password: '***' });
  assert.deepEqual(await api(`/projects/${id(project)}/triggers`), []);
});

test('a template changes nothing outside what the operator allows', async () => {
  const step = (action, input) => [{ id: 'one', action, input }];
  const other = `${host}?owner=${top}/other&repo=x`;
  for (const [steps, expected] of [
    [step('publish:gitlab', { repoUrl: other }), /only .*\/eng is allowed: add .*\/other to the template's `owners`/],
    [step('publish:gitlab', { repoUrl: `${host}?owner=${org}-evil&repo=x` }), /is allowed/],
    [step('publish:gitlab', { repoUrl: `${host}?owner=${org}&repo=x`, settings: { namespace_id: 1 } }), /setting namespace_id is not supported/],
    [step('publish:gitlab', { repoUrl: `${host}?owner=${org}/../other&repo=x` }), /not the path of a group/],
    [step('publish:gitlab', { repoUrl: 'gitlab.com?owner=a&repo=x' }), /gitlab\.com/],
    [step('gitlab:group:ensureExists', { repoUrl: host, path: [`${top}`, 'new'] }), /is allowed/],
    [step('publish:gitlab:merge-request', { repoUrl: infrastructure, title: 't', branchName: 'main', description: '' }), /two branch names/],
  ]) {
    await publish({ steps });
    const preview = await act('preview', {});
    assert.match((preview.blockers ?? [preview.error?.message]).join(), expected);
  }
});

test('a change after the preview stops the run before anything is made', async () => {
  await publish({
    steps: [
      { id: 'write', action: 'fetch:template', input: { url: './skeleton', values: {} } },
      { id: 'publish', action: 'publish:gitlab', input: { repoUrl: `${host}?owner=${org}&repo=late` } },
      { id: 'open', action: 'publish:gitlab:merge-request', input: { repoUrl: infrastructure, title: 't', branchName: 'late', targetPath: 'late', sourcePath: '.' } },
    ],
  }, { 'skeleton/a.txt': 'a\n' });
  const preview = await act('preview', {});
  assert.equal(preview.blockers, undefined, JSON.stringify(preview.blockers));
  await send('infrastructure', { 'late/a.txt': 'someone else\n' });
  const run = await act('run', {}, confirmed(preview));
  assert.equal(run.status, 'failed');
  assert.match(JSON.stringify(run), /changed after the preview; nothing was changed/);
  assert.equal((await request(`/projects/${id(`${org}/late`)}`)).status, 404);
});

test('a merge request from a branch that is there says what it proposes', async () => {
  const open = (input) => publish({ steps: [{ id: 'open', action: 'publish:gitlab:merge-request', input: { repoUrl: infrastructure, title: 'Ready', description: '', branchName: 'ready', commitAction: 'skip', ...input } }] });
  const project = `/projects/${id(`${org}/infrastructure`)}`;
  const change = (content, more) => api(`${project}/repository/commits`, 'POST', { branch: 'ready', commit_message: content, actions: [{ action: 'create', file_path: `${content}.txt`, content }], ...more });
  const first = await change('one', { start_branch: 'main' });
  await open();
  const preview = await act('preview', {});
  assert.equal(preview.blockers, undefined, JSON.stringify(preview.blockers));
  assert.equal(preview.effects[0].after.proposes, first.id);
  // Someone adds a commit that the requester did not see.
  await change('two');
  const run = await act('run', {}, confirmed(preview));
  assert.equal(run.status, 'failed');
  assert.match(JSON.stringify(run), /changed after the preview; nothing was changed/);
  await both({});
  assert.equal((await api(`${project}/merge_requests?source_branch=ready`)).length, 1);
});

test('a project whose answer is lost is reported', async () => {
  const cut = createServer(async (from, to) => {
    const body = Buffer.concat(await Array.fromAsync(from));
    const answer = await fetch(url + from.url, { method: from.method, headers: { 'PRIVATE-TOKEN': token, 'content-type': 'application/json' }, body: from.method === 'GET' ? undefined : body });
    if (from.method === 'POST') return void from.socket.destroy();
    to.writeHead(answer.status, { 'content-type': answer.headers.get('content-type') ?? 'text/plain' });
    to.end(Buffer.from(await answer.arrayBuffer()));
  });
  await new Promise((ok) => cut.listen(0, '127.0.0.1', ok));
  const at = `127.0.0.1:${cut.address().port}`;
  try {
    await publish({ steps: [{ id: 'publish', action: 'publish:gitlab', input: { repoUrl: `${at}?owner=${org}&repo=lost`, sourcePath: false } }] });
    const more = { url: `http://${at}` };
    const preview = await act('preview', {}, {}, {}, more);
    assert.equal(preview.blockers, undefined, JSON.stringify(preview.blockers));
    const run = await act('run', {}, confirmed(preview), {}, more);
    assert.equal((await request(`/projects/${id(`${org}/lost`)}`)).status, 200);
    assert.match(JSON.stringify(run), /the change may have been made.*it is not known whether this was made/);
  } finally {
    cut.closeAllConnections();
    cut.close();
  }
});
