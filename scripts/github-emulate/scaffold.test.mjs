// Backstage software templates run through the GitHub connector, against Emulate. contract.mjs checks
// every request against GitHub's published description.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { after, afterEach, before, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { createEmulator } from 'emulate';
import { forward, serve } from './contract.mjs';
import { parseMessages } from './messages.mjs';

const binary = fileURLToPath(new URL('../../target/debug/seikika-connector-github', import.meta.url));
const org = 'seikika-fixture';
const token = 'emulate-test-token';
const source = `/repos/${org}/software-templates`;
/** What the emulator does not have. GitHub's description still checks each request. */
const ABSENT = /\/(environments|actions\/variables|actions\/oidc|actions\/secrets)(\/|$)/;
/** Requests to set a secret, as their path and what they send. */
const secrets = [];
function absent(method, url, body) {
  if (url.endsWith('/secrets/public-key')) return { status: 200, body: { key_id: '7', key: Buffer.alloc(32, 9).toString('base64') } };
  if (method === 'PUT' && url.includes('/secrets/')) secrets.push([url, typeof body === 'string' || Buffer.isBuffer(body) ? JSON.parse(body) : body]);
  return { status: 201, body: {} };
}
let github;
let checked;

async function api(path, method = 'GET', body) {
  const response = await fetch(`${github.url}${path}`, {
    method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: JSON.stringify(body),
  });
  const text = await response.text();
  assert.ok(response.ok, `${method} ${path}: HTTP ${response.status} ${text}`);
  return text ? JSON.parse(text) : undefined;
}

before(async () => {
  delete process.env.EMULATE_BASE_URL;
  delete process.env.PORTLESS_URL;
  github = await createEmulator({
    service: 'github', hostname: '127.0.0.1', port: 0,
    seed: {
      tokens: { [token]: { login: 'maintainer', scopes: ['repo', 'admin:org'] } },
      github: {
        users: [{ login: 'maintainer' }, { login: 'ann' }],
        orgs: [{ login: org, members: [{ login: 'maintainer', role: 'admin' }] }],
        repos: [
          { owner: org, name: 'software-templates', private: true, default_branch: 'main' },
          { owner: org, name: 'infrastructure', private: true, default_branch: 'trunk' },
        ],
      },
    },
  });
  const pass = forward(github.url);
  checked = await serve(async (method, url, body, headers) => (ABSENT.test(url) ? absent(method, url, body) : pass(method, url, body, headers)));
});

beforeEach(async () => {
  github.reset();
  await api(`/orgs/${org}/teams`, 'POST', { name: 'payments' });
});

afterEach(() => assert.deepEqual(checked.wrong.splice(0), [], 'requests that GitHub does not document'));

after(async () => {
  await checked?.close();
  await github?.close();
});

/** Commit a template: its steps and output, and the files beside it. */
async function publish({ parameters, steps, output = {} }, files = {}) {
  const template = {
    apiVersion: 'scaffolder.backstage.io/v1beta3', kind: 'Template', metadata: { name: 'service' },
    spec: { type: 'service', owner: 'platform', parameters, steps, output },
  };
  const tree = Object.entries({ 'template.yaml': JSON.stringify(template), ...files }).map(([path, content]) => (
    { path: `node/${path}`, mode: path.endsWith('.sh') ? '100755' : '100644', type: 'blob', content }));
  const head = (await api(`${source}/git/ref/heads/main`)).object.sha;
  const { sha } = await api(`${source}/git/trees`, 'POST', { tree });
  const commit = await api(`${source}/git/commits`, 'POST', { message: 'templates', tree: sha, parents: [head] });
  await api(`${source}/git/refs/heads/main`, 'PATCH', { sha: commit.sha });
  return commit.sha;
}

async function act(command, inputs, extra = {}, options = {}) {
  const templates = { create: { repository: `${org}/software-templates`, ref: 'main', template: 'node/template.yaml', ...options } };
  const env = { SEIKIKA_CONNECTOR_CONFIG: JSON.stringify({ org, apiUrl: checked.url, token, inventory: false, templates }) };
  const stdout = await new Promise((resolve, reject) => {
    const child = execFile(binary, { env, timeout: 30_000 }, (error, output, stderr) => (error ? reject(new Error(stderr, { cause: error })) : resolve(output)));
    child.stdin.end(`${JSON.stringify({
      type: 'command', command, command_id: `cmd_${command}`, action: 'create', action_version: 'v1',
      entity: { id: 'template:create' }, identity: { mode: 'service', principal: 'user:ann' }, inputs, ...extra,
    })}\n`);
  });
  const messages = parseMessages(stdout);
  return { ...messages.at(-1), log: messages.filter((m) => m.type === 'log').map((m) => m.message) };
}

/** Preview, then confirm what the preview showed. */
async function both(inputs, options) {
  const preview = await act('preview', inputs, {}, options);
  assert.equal(preview.blockers, undefined);
  const run = await act('run', inputs, { run_id: 'run_1', plan: preview.plan, confirmed_effects: preview.effects }, options);
  assert.equal(run.status, 'succeeded', JSON.stringify(run));
  return { preview, run };
}

const read = async (repository, path, ref) =>
  String(Buffer.from((await api(`/repos/${org}/${repository}/contents/${path}${ref ? `?ref=${ref}` : ''}`)).content, 'base64'));

const picker = { type: 'object', required: ['repoUrl'], properties: { repoUrl: { type: 'string', 'ui:field': 'RepoUrlPicker' }, owner: { type: 'string', 'ui:field': 'OwnerPicker' }, port: { type: 'number', default: 8080 } } };

test('a template creates a repository with its settings, as the preview said', async () => {
  const commit = await publish({
    parameters: [picker],
    steps: [
      { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', values: { name: '${{ (parameters.repoUrl | parseRepoUrl).repo }}', owner: '${{ parameters.owner }}', port: '${{ parameters.port }}' } } },
      { id: 'publish', action: 'publish:github', input: {
        allowedHosts: ['github.com'], repoUrl: '${{ parameters.repoUrl }}', description: 'A ledger\n', defaultBranch: 'trunk', repoVisibility: 'public',
        topics: ['Java'], collaborators: [{ team: 'group:default/payments', access: 'push' }, { user: 'user:default/ann', access: 'admin' }],
        repoVariables: { REGION: 'eu' }, secrets: { NPM: 'npm-token-value' }, gitCommitMessage: 'Start', gitAuthorName: 'Ann', requiredCommitSigning: false,
      } },
      { id: 'environment', action: 'github:environment:create', input: {
        repoUrl: '${{ parameters.repoUrl }}', name: 'prod', reviewers: ['group:default/payments', 'user:default/ann'], customBranchPolicyNames: ['main'],
        deploymentBranchPolicy: { protected_branches: false, custom_branch_policies: true }, environmentVariables: { A: 'b' }, secrets: { DEPLOY: 'deploy-token-value' },
      } },
      { id: 'hook', action: 'github:webhook', input: { repoUrl: '${{ parameters.repoUrl }}', webhookUrl: 'https://hooks.example/x', webhookSecret: 'hush' } },
      { id: 'register', action: 'catalog:register', input: { repoContentsUrl: '${{ steps.publish.output.repoContentsUrl }}', catalogInfoPath: '/catalog-info.yaml' } },
    ],
    output: { links: [{ title: 'Repository', url: '${{ steps.publish.output.remoteUrl }}' }, { title: 'Service', entityRef: '${{ steps.register.output.entityRef }}' }] },
  }, {
    'skeleton/catalog-info.yaml': 'apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: ${{ values.name }}\nspec:\n  owner: ${{ values.owner }}\n',
    'skeleton/${{ values.name | upper }}.md': 'port {{ x }} {%- if values.port > 80 %} high{% endif %}\n',
    'skeleton/start.sh': 'echo ${{ values.name }}\n',
  });
  const { preview, run } = await both({ repoUrl: 'ledger', owner: 'group:payments' });
  assert.deepEqual(preview.warnings, ['publish:github has no input allowedHosts, so it is ignored']);
  assert.deepEqual(preview.effects.map((e) => `${e.operation} ${e.resource}`), [
    `create github:repository/${org}/ledger`, `grant github:team/${org}/payments`, 'grant github:user/ann',
    `update github:topics/${org}/ledger`, `create github:actions-variable/${org}/ledger/REGION`, `update github:actions-secret/${org}/ledger/NPM`, `create github:contents/${org}/ledger`,
    `update github:branch-protection/${org}/ledger/trunk`, `create github:environment/${org}/ledger/prod`, `update github:actions-secret/${org}/ledger/prod/DEPLOY`,
    `create github:webhook/${org}/ledger/https://hooks.example/x`,
  ]);
  assert.ok(!/hush|token-value/.test(JSON.stringify([preview, run])));
  const sent = secrets.splice(0);
  assert.deepEqual(sent.map(([url, body]) => [url.split(`${org}/ledger/`)[1], body.key_id]), [['actions/secrets/NPM', '7'], ['environments/prod/secrets/DEPLOY', '7']]);
  // A sealed box is 48 bytes longer than what it holds.
  assert.deepEqual(sent.map(([, body]) => Buffer.from(body.encrypted_value, 'base64').length), [15 + 48, 18 + 48]);
  assert.deepEqual(run.effects, preview.effects);
  assert.deepEqual(preview.effects[6].after.files, ['.seikika-template.json', 'LEDGER.md', 'catalog-info.yaml', 'start.sh']);
  assert.equal(await read('ledger', 'LEDGER.md'), 'port {{ x }} high\n');
  assert.match(await read('ledger', 'catalog-info.yaml'), /name: ledger\nspec:\n {2}owner: group:default\/payments/);
  const made = await api(`/repos/${org}/ledger`);
  assert.deepEqual([made.default_branch, made.description, made.topics], ['trunk', 'A ledger', ['java']]);
  const branches = await api(`/repos/${org}/ledger/branches`);
  assert.deepEqual(branches.map((b) => b.name), ['trunk']);
  const tree = await api(`/repos/${org}/ledger/git/trees/trunk?recursive=1`);
  assert.equal(tree.tree.find((e) => e.path === 'start.sh').mode, '100755');
  const marker = JSON.parse(await read('ledger', '.seikika-template.json'));
  assert.deepEqual([marker.template.commit, marker.values.port], [commit, 8080]);
  assert.equal(run.outputs.links[1].entityRef, 'component:default/ledger');
  assert.match(run.outputs.generatedId, /^github:generated\/\d+$/);
  assert.equal(run.outputs.templateCommit, commit);
  const last = await api(`/repos/${org}/ledger/commits/trunk`);
  assert.match(last.commit.message, /^Start\n\nSeikika-Run: run_1\nRequested-By: user:ann/);
  assert.equal(last.commit.author.name, 'Ann');
});

const change = (input = {}) => ({
  parameters: { properties: { name: { type: 'string' } } },
  steps: [
    { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', values: { name: '${{ parameters.name }}' } } },
    { id: 'pr', action: 'publish:github:pull-request', input: {
      repoUrl: `github.com?owner=${org}&repo=infrastructure`, branchName: 'add-${{ parameters.name }}', title: 'Add ${{ parameters.name }}', description: 'Please', targetPath: 'apps', ...input,
    } },
    { id: 'label', action: 'github:issues:label', input: { repoUrl: `github.com?owner=${org}&repo=infrastructure`, number: '${{ steps.pr.output.pullRequestNumber }}', labels: ['new'] } },
  ],
  output: { links: [{ title: 'Pull request', url: '${{ steps.pr.output.remoteUrl }}' }] },
});
const skeleton = { 'skeleton/${{ values.name }}.yaml': 'name: ${{ values.name }}\n' };

test('a template opens a pull request with changes and deletions', async () => {
  const content = Buffer.from('old').toString('base64');
  await api(`/repos/${org}/infrastructure/contents/apps/old.yaml`, 'PUT', { message: 'old', content });
  await publish(change({ filesToDelete: ['old.yaml', 'never.yaml'], reviewers: ['ann'], assignees: ['ann'] }), skeleton);
  const { preview, run } = await both({ name: 'ledger' });
  assert.deepEqual(preview.effects[0].after.files, ['apps/ledger.yaml']);
  assert.deepEqual(preview.effects[0].after.deleted, ['apps/never.yaml', 'apps/old.yaml']);
  const number = Number(run.outputs.links[0].url.split('/').at(-1));
  const pull = await api(`/repos/${org}/infrastructure/pulls/${number}`);
  assert.deepEqual([pull.title, pull.body, pull.base.ref, pull.head.ref], ['Add ledger', 'Please', 'trunk', 'add-ledger']);
  assert.deepEqual(pull.labels.map((l) => l.name), ['new']);
  assert.equal(await read('infrastructure', 'apps/ledger.yaml', 'add-ledger'), 'name: ledger\n');
  await assert.rejects(read('infrastructure', 'apps/old.yaml', 'add-ledger'), /HTTP 404/);

  const again = await act('preview', { name: 'ledger' });
  assert.match(again.blockers.join(), /already has a branch add-ledger/);
  // With `update`, the same branch and pull request take the new files.
  await publish(change({ update: true }), { 'skeleton/${{ values.name }}.yaml': 'second\n' });
  const second = await both({ name: 'ledger' });
  assert.match(second.preview.effects[0].detail, /replacing what add-ledger holds$/);
  assert.match(second.preview.effects[0].after.replaces, /^[0-9a-f]{40}$/);
  await publish(change({ update: true, branchName: 'trunk', targetBranchName: 'add-ledger' }), skeleton);
  assert.match((await act('preview', { name: 'ledger' })).blockers.join(), /trunk is the default branch/);
  assert.equal(second.run.outputs.links[0].url, run.outputs.links[0].url);
  assert.equal(await read('infrastructure', 'apps/ledger.yaml', 'add-ledger'), 'second\n');
});

test('a preview says what stops a template', async () => {
  const blockers = async (template, inputs = {}, options = {}, files = skeleton) => {
    await publish(template, files);
    const preview = await act('preview', inputs, {}, options);
    return `${preview.blockers?.join('\n')}`;
  };
  const step = (action, input = {}, parameters = {}) => ({ parameters, steps: [{ id: 's', action, input }] });
  assert.match(await blockers(step('acme:thing')), /step s uses acme:thing, which this connector does not run/);
  assert.match(await blockers(step('publish:github', { repoUrl: 'github.com?owner=other&repo=x' })), /add other to the template's `owners`/);
  assert.match(await blockers(step('publish:github', { repoUrl: `github.com?owner=${org}&repo=infrastructure` })), /already exists/);
  assert.match(await blockers(step('github:repo:push', { repoUrl: `github.com?owner=${org}&repo=infrastructure` })), /it replaces everything in .*infrastructure, which this template did not create/);
  assert.match(await blockers(step('publish:github', { repoUrl: `github.com?owner=${org}&repo=.github` })), /a meaning for all of/);
  assert.match(await blockers(step('github:environment:create', { repoUrl: `github.com?owner=${org}&repo=infrastructure`, name: 'prod', reviewers: ['user:default/nobody'] })), /GitHub has no reviewer user:default\/nobody/);
  assert.match(await blockers(step('publish:github', { repoUrl: `github.com?owner=${org}&repo=x`, secrets: { 'A B': 'b' } })), /"A B" is not the name of a secret/);
  assert.match(await blockers(step('fetch:template', { url: 'https://github.com/other/templates/tree/main/x' })), /reads other\/templates: add other\/templates to the template's `sources`/);
  assert.match(await blockers(step('fetch:plain', { url: 'https://evil.example/a/b' })), /not in github\.com/);
  assert.match(await blockers(step('github:actions:dispatch', { repoUrl: `github.com?owner=${org}&repo=infrastructure`, workflowId: 'x.yml', branchOrTagName: 'main' })), /no workflow x\.yml/);
  assert.match(await blockers(step('debug:log', { message: '${{ secrets.KEY }}' })), /reads secrets\.KEY/);
  assert.match(await blockers(step('debug:log', {}, { required: ['a'], properties: { a: { type: 'string' } } })), /"a" is a required property/);
  assert.match(await blockers(step('fs:delete', { files: ['../x'] })), /the template fails/);
  assert.match(await blockers(step('catalog:fetch', { entityRef: 'component:a' })), /name a Backstage-compatible catalog as \/api\/catalog/);
});

test('a step for another tool can start a workflow, or be left out', async () => {
  const workflow = Buffer.from('on: workflow_dispatch\n').toString('base64');
  await api(`/repos/${org}/infrastructure/contents/.github/workflows/argocd.yml`, 'PUT', { message: 'w', content: workflow });
  await publish({
    parameters: {},
    steps: [{ id: 'argo', action: 'argocd:create-resources', input: { appName: 'ledger' } }, { id: 'tell', action: 'notification:send', input: { recipients: 'broadcast' } }],
  });
  const dispatches = [];
  const pass = forward(github.url);
  const server = await serve(async (method, url, body, headers) => {
    if (!url.endsWith('/dispatches')) return pass(method, url, body, headers);
    dispatches.push([url, body]);
    return { status: 204 };
  });
  const real = checked;
  checked = server;
  try {
    const actions = { 'argocd:create-resources': { workflow: `${org}/infrastructure/.github/workflows/argocd.yml@trunk` }, 'notification:send': 'skip' };
    const { preview } = await both({}, { actions });
    assert.deepEqual(preview.warnings, ['step tell does nothing here: notification:send is skipped']);
    assert.deepEqual(dispatches, [[`/repos/${org}/infrastructure/actions/workflows/argocd.yml/dispatches`,
      { ref: 'trunk', inputs: { action: 'argocd:create-resources', step: 'argo', input: '{"appName":"ledger"}' } }]]);
    assert.deepEqual(server.wrong, []);
  } finally {
    checked = real;
    await server.close();
  }
});

test('a run makes only what was confirmed, and says what a failure leaves behind', async () => {
  await publish(change(), skeleton);
  const preview = await act('preview', { name: 'ledger' });
  // A new template version does not reach a run that was confirmed before it.
  await publish(change({ title: 'Something else' }), skeleton);
  const other = await act('run', { name: 'other' }, { run_id: 'r', plan: preview.plan, confirmed_effects: preview.effects });
  assert.match(other.errors[0].message, /changed after the preview; nothing was changed/);
  const none = await act('run', { name: 'ledger' }, { run_id: 'r', confirmed_effects: [] });
  assert.match(none.errors[0].message, /no previewed template/);
  assert.deepEqual(await api(`/repos/${org}/infrastructure/pulls?state=all`), []);

  const steps = change().steps.slice(0, 2);
  steps.push({ id: 'issue', action: 'github:issues:create', input: { repoUrl: `github.com?owner=${org}&repo=infrastructure`, title: 'Next' } });
  await publish({ ...change(), steps }, skeleton);
  const plan = await act('preview', { name: 'ledger' });
  const pass = forward(github.url);
  const server = await serve(async (method, url, body, headers) => (method === 'POST' && url.endsWith('/issues')
    ? { status: 403, body: { message: 'Issues are disabled' } } : pass(method, url, body, headers)));
  const real = checked;
  checked = server;
  try {
    const run = await act('run', { name: 'ledger' }, { run_id: 'r', plan: plan.plan, confirmed_effects: plan.effects });
    assert.equal(run.status, 'failed');
    assert.match(run.errors[0].message, /step issue: .*Issues are disabled.*already made, and are not undone: Open a pull request/);
  } finally {
    checked = real;
    await server.close();
  }
});

/** Serve GitHub with some answers of its own while `work` runs. */
async function answering(answer, work) {
  const pass = forward(github.url);
  const server = await serve(async (method, url, body, headers) => answer(method, url, body) ?? pass(method, url, body, headers));
  const real = checked;
  checked = server;
  try {
    return await work();
  } finally {
    checked = real;
    await server.close();
  }
}

const confirmed = ({ plan, effects }) => ({ run_id: 'r', plan, confirmed_effects: effects });

test('a failure says what is done, also when only a part of a change is', async () => {
  await publish(change(), skeleton);
  const plan = await act('preview', { name: 'ledger' });
  const refuse = (method, url) => (method === 'POST' && url.endsWith('/pulls') ? { status: 422, body: { message: 'Validation Failed' } } : undefined);
  const run = await answering(refuse, () => act('run', { name: 'ledger' }, confirmed(plan)));
  assert.equal(run.status, 'failed');
  assert.match(run.errors[0].message, /Validation Failed.*already made, and are not undone: Open a pull request .*\(only a part of it\)/);
  assert.equal(run.effects.length, 1);
  assert.match(await read('infrastructure', 'apps/ledger.yaml', 'add-ledger'), /ledger/);

  // A read that fails after the first change ends the run like any other step.
  await publish({ parameters: {}, steps: [
    { id: 'issue', action: 'github:issues:create', input: { repoUrl: `github.com?owner=${org}&repo=infrastructure`, title: 'Next' } },
    { id: 'more', action: 'fetch:plain', input: { url: './skeleton' } },
    { id: 'last', if: '${{ failure() }}', action: 'debug:log', input: { message: 'cleaning up' } },
  ] }, skeleton);
  const second = await act('preview', {});
  let issued = false;
  const lost = (method, url) => {
    issued ||= method === 'POST' && url.endsWith('/issues');
    return issued && url.includes('/git/blobs/') ? { status: 500, body: { message: 'Server Error' } } : undefined;
  };
  const cut = await answering(lost, () => act('run', {}, confirmed(second)));
  assert.match(cut.errors[0].message, /step more: .*already made, and are not undone: Create the issue/);
  assert.ok(cut.log.includes('cleaning up'), JSON.stringify(cut.log));
});

test('a list that GitHub cuts short hides neither a file to delete nor one of the template', async () => {
  const content = Buffer.from('old').toString('base64');
  await api(`/repos/${org}/infrastructure/contents/apps/old.yaml`, 'PUT', { message: 'old', content });
  await publish(change({ filesToDelete: ['old.yaml', 'never.yaml'] }), skeleton);
  const cut = (repository) => (method, url) => (method === 'GET' && url.startsWith(`/repos/${org}/${repository}/git/trees/`)
    ? { status: 200, body: { sha: 'f'.repeat(40), url: 'https://api.github.com/x', tree: [], truncated: true } } : undefined);
  const { run } = await answering(cut('infrastructure'), () => both({ name: 'ledger' }));
  assert.deepEqual(run.effects[0].after.deleted, ['apps/never.yaml', 'apps/old.yaml']);
  await assert.rejects(read('infrastructure', 'apps/old.yaml', 'add-ledger'), /HTTP 404/);
  assert.equal(await read('infrastructure', 'apps/ledger.yaml', 'add-ledger'), 'name: ledger\n');

  const preview = await answering(cut('software-templates'), () => act('preview', { name: 'ledger' }));
  assert.match(preview.blockers?.join(), /software-templates holds too many files to read/);
});

test('a secret that GitHub repeats in an error is not shown', async () => {
  await publish({ parameters: {}, steps: [
    { id: 'publish', action: 'publish:github', input: { repoUrl: `github.com?owner=${org}&repo=ledger`, protectDefaultBranch: false, secrets: { NPM: 'npm-token-value' } } },
  ] });
  const preview = await act('preview', {});
  const refuse = (method, url, body) => {
    if (method === 'PUT' && url.includes('/actions/secrets/')) return { status: 422, body: { message: 'cannot store npm-token-value' } };
    return ABSENT.test(url) ? absent(method, url, body) : undefined;
  };
  const run = await answering(refuse, () => act('run', {}, confirmed(preview)));
  assert.match(run.errors[0].message, /cannot store \*\*\*/);
  assert.doesNotMatch(JSON.stringify(run), /npm-token-value/);
});

test('a run changes nothing that the preview did not show', async () => {
  const repoUrl = `github.com?owner=${org}&repo=infrastructure`;
  await publish({ parameters: {}, steps: [
    { id: 'first', action: 'github:issues:create', input: { repoUrl, title: 'First' } },
    // GitHub's answer takes the place of a predicted one, and nothing else differs.
    { id: 'second', action: 'github:issues:create', input: { repoUrl, title: 'Second', body: 'After ${{ steps.first.output.issueUrl }}, number ${{ steps.first.output.issueNumber }}' } },
    { id: 'task', action: 'github:issues:create', input: { repoUrl, title: 'Task ${{ context.task.id }}' } },
  ] });
  await api(`/repos/${org}/infrastructure/issues`, 'POST', { title: 'Older' });
  await both({});

  const service = createServer((_, response) => {
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end('{"role":"admin"}');
  });
  await new Promise((ok) => service.listen(0, '127.0.0.1', ok));
  try {
    const options = { endpoints: { '/api/proxy/people': { url: `http://127.0.0.1:${service.address().port}` } } };
    await publish({ parameters: {}, steps: [
      { id: 'reg', action: 'http:backstage:request', input: { path: '/proxy/people/items', method: 'DELETE', params: { id: 42 }, headers: { Host: 'admin.internal' } } },
      { id: 'say', action: 'github:issues:create', input: { repoUrl, title: "Give ${{ steps.reg.output.body.role or 'pull' }}" } },
    ] });
    const preview = await act('preview', {}, {}, options);
    assert.equal(preview.effects[0].after.query, 'id=42');
    assert.match(preview.warnings.join('\n'), /header host is ignored\n.*the answer of step reg is not known before the run/);
    const run = await act('run', {}, confirmed(preview), options);
    assert.equal(run.status, 'failed');
    assert.match(run.errors[0].message, /Create the issue "Give admin".*: this is not what the preview showed.*already made/);
  } finally {
    service.close();
  }
});

test('a warning about YAML that a template reads does not stop it', async () => {
  await publish({
    parameters: {},
    steps: [
      { id: 'read', action: 'roadiehq:utils:fs:parse', input: { path: 'odd.yaml', parser: 'yaml' } },
      { id: 'write', action: 'roadiehq:utils:fs:write', input: { path: 'odd.yaml', content: 'name: !unknown ledger\n' } },
    ].reverse(),
    output: { text: [{ title: 'Name', content: '${{ steps.read.output.content.name }}' }] },
  });
  const run = await both({});
  assert.equal(run.run.outputs.text[0].content, 'ledger');
});

test('a dot names the whole workspace', async () => {
  const fetch = (id, more) => ({ id, action: 'fetch:template', input: { url: './skeleton', values: { name: 'x' }, ...more } });
  await publish({
    parameters: {},
    steps: [
      fetch('old', { targetPath: 'old' }),
      { id: 'clear', action: 'fs:delete', input: { files: ['.'] } },
      fetch('raw', { copyWithoutTemplating: ['.'] }),
      { id: 'publish', action: 'publish:github', input: { repoUrl: `github.com?owner=${org}&repo=dot` } },
      { id: 'register', action: 'catalog:register', input: { repoContentsUrl: '${{ steps.publish.output.repoContentsUrl }}' } },
    ],
    output: { links: [{ title: 'File', url: '${{ steps.register.output.catalogInfoUrl }}' }] },
  }, { 'skeleton/a.txt': '${{ values.name }}\n' });
  const { run } = await both({});
  assert.match(JSON.stringify(run.outputs), /\/dot\/tree\/main\/catalog-info\.yaml/);
  assert.equal(await read('dot', 'a.txt'), '${{ values.name }}\n');
  await assert.rejects(read('dot', 'old/a.txt'), /HTTP 404/);
});

test('a template cannot hold the connector up', async () => {
  const blockers = async (steps, files = skeleton) => {
    await publish({ parameters: {}, steps }, files);
    return `${(await act('preview', {})).blockers?.join()}`;
  };
  const fetch = { id: 'fetch', action: 'fetch:plain', input: { url: './skeleton' } };
  assert.match(await blockers([fetch, { id: 'double', each: '${{ range(0, 40) }}', action: 'workspace:template', input: { sourcePath: './', targetPath: 'c${{ each.value }}', values: {} } }]), /the workspace is too large/);
  assert.match(await blockers([{ id: 'loop', each: '${{ range(0, 1001) }}', action: 'debug:log', input: { message: 'x' } }]), /repeats its steps more than 1000 times/);
  assert.match(await blockers([1, 2].map((id) => ({ id: `wait${id}`, action: 'debug:wait', input: { minutes: 4 } }))), /waits for more than 5 minutes/);
  const location = 'apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: {name: self}\nspec: {targets: [".//catalog-info.yaml"]}\n';
  assert.equal(await blockers([fetch,
    { id: 'publish', action: 'publish:github', input: { repoUrl: `github.com?owner=${org}&repo=loop` } },
    { id: 'register', action: 'catalog:register', input: { repoContentsUrl: '${{ steps.publish.output.repoContentsUrl }}' } },
  ], { 'skeleton/catalog-info.yaml': location }), 'undefined');
});

test('a template calls the services that the operator named, and shows no secret', async () => {
  const calls = [];
  const service = createServer(async (request, response) => {
    const body = Buffer.concat(await Array.fromAsync(request)).toString();
    calls.push([request.method, request.url, request.headers.authorization, body]);
    const answers = {
      '/v1/plans?tier=gold': { plan: 'gold-1' },
      '/v1/accounts': { id: 7, echoed: request.headers.authorization },
      '/api/catalog/entities/by-refs': { items: [{ kind: 'Component', metadata: { name: 'ledger' }, spec: { owner: 'payments' } }] },
    };
    response.writeHead(request.url in answers ? 200 : 404, { 'content-type': 'application/json' });
    response.end(JSON.stringify(answers[request.url] ?? {}));
  });
  await new Promise((ok) => service.listen(0, '127.0.0.1', ok));
  const at = `http://127.0.0.1:${service.address().port}`;
  const headers = { Authorization: 'Bearer hush-hush' };
  const options = {
    endpoints: { '/api/proxy/billing': { url: `${at}/v1`, headers }, '/api/catalog': { url: `${at}/api/catalog`, headers } },
    secrets: { KEY: 'quiet"key' }, passwords: { pin: 'quiet-pin' },
  };
  try {
    const request = (id, input) => ({ id, action: 'http:backstage:request', input });
    await publish({
      parameters: { required: ['pin'], properties: { pin: { type: 'string', 'ui:widget': 'password' } } },
      steps: [
        { id: 'owner', action: 'catalog:fetch', input: { entityRef: 'component:ledger' } },
        request('plan', { path: '/proxy/billing/plans', method: 'GET', params: { tier: 'gold' } }),
        request('account', { path: '/api/proxy/billing/accounts', method: 'POST', body: {
          plan: '${{ steps.plan.output.body.plan }}', owner: '${{ steps.owner.output.entity.spec.owner }}', key: '${{ secrets.KEY }}', pin: '${{ parameters.pin }}',
        } }),
        { id: 'say', action: 'debug:log', input: { message: 'the key is ${{ secrets.KEY }}' } },
      ],
      output: { text: [{ title: 'Account', content: '${{ steps.account.output.body.id }} ${{ steps.account.output.body.echoed }}' }] },
    });
    const preview = await act('preview', {}, {}, options);
    assert.deepEqual(preview.effects, [{
      resource: `http:${at}/v1/accounts#account`, operation: 'update', detail: `Send POST ${at}/v1/accounts`,
      after: { method: 'POST', body: { plan: 'gold-1', owner: 'payments', key: '***', pin: '***' } },
    }]);
    assert.ok(calls.every(([method, url]) => method === 'GET' || url.endsWith('by-refs')), 'a preview only reads');
    const run = await act('run', {}, { run_id: 'run_1', plan: preview.plan, confirmed_effects: preview.effects }, options);
    assert.equal(run.status, 'succeeded', JSON.stringify(run));
    assert.deepEqual(run.outputs.text[0].content, '7 ***');
    assert.deepEqual(calls.filter(([method, url]) => method === 'POST' && url === '/v1/accounts'), [
      ['POST', '/v1/accounts', 'Bearer hush-hush', '{"key":"quiet\\"key","owner":"payments","pin":"quiet-pin","plan":"gold-1"}'],
    ]);
    for (const shown of [preview, run]) assert.doesNotMatch(JSON.stringify(shown), /hush|quiet/);
    assert.ok(run.log.includes('the key is ***'), JSON.stringify(run.log));

    assert.match((await act('preview', { pin: 'x' }, {}, options)).blockers.join(), /pin is set for the template, and takes no answer/);

    await publish({ parameters: {}, steps: [request('missing', { path: '/proxy/billing/nothing', method: 'GET' })] });
    assert.match((await act('preview', {}, {}, options)).blockers.join(), /answered HTTP 404/);
    await publish({ parameters: {}, steps: [request('other', { path: '/proxy/other', method: 'GET' })] });
    assert.match((await act('preview', {}, {}, options)).blockers.join(), /say where that is under the template's `endpoints`/);
  } finally {
    service.close();
  }
});
