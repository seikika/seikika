import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createServer } from 'node:http';
import { after, afterEach, before, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createEmulator } from 'emulate';
import { example, forward, serve } from './contract.mjs';
import { parseMessages } from './messages.mjs';

const binary = fileURLToPath(new URL('../../target/debug/seikika-connector-github', import.meta.url));
const org = 'seikika-fixture';
const token = 'emulate-test-token';
const appId = 12345;
const installationId = 67890;
const activeRepo = `/repos/${org}/active`;
const archivedRepo = `/repos/${org}/archived`;
const unknownId = 2147483647;
const preferredOwners = {
  repo: 'active',
  rules: [
    { pattern: '*', owners: ['@seikika-fixture/core'] },
    { pattern: '/docs/', owners: ['@seikika-fixture/docs', '@direct-admin'] },
  ],
};
let github;
let checked;
let activeId;
let archivedId;
let preferredSha;
let rootSha;

async function api(path, method = 'GET', body) {
  const response = await fetch(`${github.url}${path}`, {
    method,
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    redirect: 'error',
    signal: AbortSignal.timeout(5_000),
  });
  const text = await response.text();
  assert.ok(response.ok, `${method} ${path}: HTTP ${response.status} ${text}`);
  return text ? JSON.parse(text) : undefined;
}

async function writeCodeowners(path, text) {
  const { content } = await api(`${activeRepo}/contents/${path}`, 'PUT', {
    message: `Add ${path}`,
    content: Buffer.from(text).toString('base64'),
  });
  return content.sha;
}

before(async () => {
  // Keep the advertised URL on this listener even when the shell is configured for portless.
  delete process.env.EMULATE_BASE_URL;
  delete process.env.PORTLESS_URL;
  github = await createEmulator({
    service: 'github',
    hostname: '127.0.0.1',
    port: 0,
    seed: {
      tokens: { [token]: { login: 'maintainer', scopes: ['repo', 'admin:org'] } },
      github: {
        strict_scopes: true,
        users: [{ login: 'maintainer' }, { login: 'direct-admin' }],
        orgs: [{ login: org, members: [{ login: 'maintainer', role: 'admin' }] }],
        repos: [
          { owner: org, name: 'active', private: true, default_branch: 'trunk' },
          { owner: org, name: 'archived', private: true },
        ],
        apps: [{
          app_id: appId,
          slug: 'seikika-fixture-app',
          name: 'Seikika Fixture App',
          permissions: { contents: 'read' },
          installations: [{
            installation_id: installationId,
            account: org,
            repository_selection: 'selected',
            repositories: ['active'],
          }],
        }],
      },
    },
  });
  // The connector reaches Emulate through this check of each request.
  checked = await serve(forward(github.url));
});

afterEach(() => {
  assert.deepEqual(checked.wrong.splice(0), [], 'requests that GitHub does not document');
});

beforeEach(async () => {
  github.reset();
  ({ id: activeId } = await api(activeRepo));
  ({ id: archivedId } = await api(archivedRepo, 'PATCH', { archived: true }));
  await api(`${activeRepo}/collaborators/direct-admin`, 'PUT', { permission: 'admin' });
  preferredSha = await writeCodeowners('.github/CODEOWNERS',
    '# preferred location\n* @seikika-fixture/core\n/docs/ @seikika-fixture/docs @direct-admin # inline comment\n');
  rootSha = await writeCodeowners('CODEOWNERS', '* @seikika-fixture/root\n');
  await writeCodeowners('docs/CODEOWNERS', '* @seikika-fixture/fallback\n');
});

after(async () => {
  await checked?.close();
  await github?.close();
});

async function refresh(kind, externalIds, credentials = { token }, apiUrl = checked.url, selector) {
  const command = { type: 'command', command: 'refresh', command_id: 'cmd_refresh', kind, external_ids: externalIds };
  if (selector) command.selector = selector;
  const { registration, messages } = await exchange(command, credentials, apiUrl);
  assert.ok(registration.capabilities.refresh[kind].includes('external_ids'));
  return messages;
}

async function exchange(command, credentials, apiUrl) {
  // The connector receives only the synthetic config, even if the developer has GITHUB_TOKEN set.
  const env = { SEIKIKA_CONNECTOR_CONFIG: JSON.stringify({ org, apiUrl, ...credentials }) };
  const stdout = await new Promise((resolve, reject) => {
    const child = execFile(binary, { env, timeout: 15_000 }, (error, output, stderr) => {
      if (error) {
        const message = error.code === 'ENOENT'
          ? 'Build the connector with cargo build --locked -p seikika-connector-github.'
          : `Running the connector failed. ${stderr}`;
        reject(new Error(message, { cause: error }));
      } else {
        resolve(output);
      }
    });
    // execFile reports process failures separately, including an early exit before stdin is read.
    child.stdin.on('error', reject);
    child.stdin.end(`${JSON.stringify(command)}\n`);
  });
  const [registration, ...messages] = parseMessages(stdout);
  assert.equal(registration.type, 'register');
  assert.equal(registration.connector, 'github');
  return { registration, messages };
}

function assertRefresh(messages, kind, records, missing = []) {
  const command_id = 'cmd_refresh';
  assert.deepEqual(messages, [
    { type: 'ack', command_id },
    ...records.map(([externalId, data]) => ({ type: 'record', command_id, kind, externalId, data })),
    ...missing.map((externalId) => ({ type: 'not_found', command_id, kind, externalId })),
    { type: 'complete', command_id, status: 'succeeded', counts: { records: records.length, not_found: missing.length } },
  ]);
}

function assertFailedRefresh(messages, error) {
  assert.deepEqual(messages, [
    { type: 'ack', command_id: 'cmd_refresh' },
    {
      type: 'complete', command_id: 'cmd_refresh', status: 'failed', counts: { records: 0, not_found: 0 },
      errors: [{ code: 'source', message: error }],
    },
  ]);
}

test('repository refresh reads branch protection, admins and archive status by ID', async () => {
  await api(`${activeRepo}/branches/trunk/protection`, 'PUT', { enforce_admins: true });
  const active = `github:repo/${activeId}`;
  const archived = `github:repo/${archivedId}`;
  const unknown = `github:repo/${unknownId}`;
  const messages = await refresh('repository', [active, archived, unknown]);
  assertRefresh(messages, 'repository', [
    [active, { id: activeId, name: 'active', archived: false, default_branch_protected: true, admins: ['direct-admin'] }],
    [archived, { id: archivedId, name: 'archived', archived: true, default_branch_protected: false, admins: [] }],
  ], [unknown]);
});

test('a repository that GitHub refuses does not keep the others out', async () => {
  let limited = false;
  const server = await serve(async (method, url, body, headers) => {
    // Emulate does not list an organization's repositories.
    if (url.startsWith(`/orgs/${org}/repos`)) {
      return { status: 200, body: url.endsWith('&page=1') ? [await api(activeRepo), await api(archivedRepo)] : [] };
    }
    if (!url.startsWith(archivedRepo)) return forward(github.url)(method, url, body, headers);
    const status = limited ? 403 : 451;
    return { status, headers: limited ? { 'x-ratelimit-remaining': '0' } : {}, body: { message: 'Refused' } };
  });
  try {
    const command = { type: 'command', command: 'resync', command_id: 'cmd_all', kinds: ['repository', 'codeowners'] };
    const read = async () => (await exchange(command, { token }, server.url)).messages;
    const messages = await read();
    const active = `github:repo/${activeId}`;
    assert.deepEqual(messages.filter((m) => m.type === 'record').map((m) => m.externalId),
      [active, `github:codeowners/${activeId}`]);
    assert.ok(!messages.some((m) => m.type === 'snapshot_complete'), 'the rest is not known to be gone');
    const complete = messages.at(-1);
    assert.equal(complete.status, 'partial');
    assert.deepEqual(complete.errors.map((e) => e.externalId),
      [`github:repo/${archivedId}`, `github:codeowners/${archivedId}`]);
    // A refresh does not report it as missing, which would delete it.
    const some = await refresh('repository', [active, `github:repo/${archivedId}`], { token }, server.url);
    assert.ok(!some.some((m) => m.type === 'not_found'));

    limited = true;
    assert.equal((await read()).at(-1).status, 'failed', 'nothing can be read until the limit ends');
  } finally {
    await server.close();
  }
});

test('catalog inventory reads only the organization listing and publishes complete snapshots', async () => {
  const kind = 'repository-inventory';
  const command = { type: 'command', command: 'resync', command_id: 'cmd_inventory', kinds: [kind] };
  const repositories = Array.from({ length: 100 }, (_, i) => ({
    id: i + 1, full_name: `${org}/repo-${i + 1}`, html_url: `https://github.com/${org}/repo-${i + 1}`,
  }));
  const listing = `/orgs/${org}/repos?per_page=100&page=`;
  const requests = [];
  let secondPage = [];
  const server = createServer((req, res) => {
    requests.push([req.method, req.url]);
    const body = req.url === listing + '1' ? repositories : req.url === listing + '2' ? secondPage : null;
    res.writeHead(body === null ? 404 : 200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify(body));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    const url = `http://127.0.0.1:${server.address().port}`;
    const inventory = { token, inventory: [kind] };
    const { registration, messages } = await exchange(command, inventory, url);
    assert.deepEqual(registration.capabilities.resync, [kind]);
    assert.deepEqual(registration.capabilities.refresh, {});
    const records = messages.filter(m => m.type === 'record');
    assert.equal(records.length, 100);
    assert.deepEqual(records[0], {
      type: 'record', command_id: 'cmd_inventory', kind, externalId: 'github:repo/1',
      data: { id: 1, path: `${org}/repo-1`, web_url: `https://github.com/${org}/repo-1` },
    });
    assert.ok(messages.some(m => m.type === 'snapshot_complete' && m.kind === kind));
    assert.equal(messages.at(-1).status, 'succeeded');
    assert.deepEqual(requests.splice(0), [['GET', listing + '1'], ['GET', listing + '2']]);

    for (const invalid of [null, { message: 'invalid listing' }, [{ id: 0 }]]) {
      secondPage = invalid;
      const failed = (await exchange(command, inventory, url)).messages;
      assert.deepEqual(failed.map(m => m.type), ['ack', 'complete']);
      assert.equal(failed.at(-1).status, 'failed');
      assert.deepEqual(requests.splice(0), [['GET', listing + '1'], ['GET', listing + '2']]);
    }
  } finally {
    await new Promise((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  }
});

test('CODEOWNERS refresh follows precedence as files are removed', async () => {
  const active = `github:codeowners/${activeId}`;
  const missing = `github:codeowners/${archivedId}`;
  assertRefresh(await refresh('codeowners', [active, missing]), 'codeowners', [[active, preferredOwners]], [missing]);

  await api(`${activeRepo}/contents/.github/CODEOWNERS`, 'DELETE', {
    message: 'Remove preferred CODEOWNERS', sha: preferredSha,
  });
  assertRefresh(await refresh('codeowners', [active]), 'codeowners', [[active, {
    repo: 'active', rules: [{ pattern: '*', owners: ['@seikika-fixture/root'] }],
  }]]);

  await api(`${activeRepo}/contents/CODEOWNERS`, 'DELETE', {
    message: 'Remove root CODEOWNERS', sha: rootSha,
  });
  assertRefresh(await refresh('codeowners', [active]), 'codeowners', [[active, {
    repo: 'active', rules: [{ pattern: '*', owners: ['@seikika-fixture/fallback'] }],
  }]]);
});

test('GitHub App exchange grants access to the selected private repository', async () => {
  const appKey = github.generatedSecrets.find(({ kind, id }) => (
    kind === 'github.app_private_key' && id === String(appId)
  ));
  assert.ok(appKey, 'Emulate generated a key for the fixture App');
  const credentials = { appId: String(appId), privateKey: appKey.value, installationId: String(installationId) };
  const kind = 'codeowners';
  const active = `github:codeowners/${activeId}`;
  assertRefresh(await refresh(kind, [active], credentials), kind, [[active, preferredOwners]]);

  const { installation_tokens: issued } = await api('/_emulate/installation-tokens');
  assert.ok(issued.length > 0, 'the connector exchanged an App JWT for an installation token');
  for (const entry of issued) {
    assert.equal(entry.installation.id, installationId);
    assert.deepEqual(entry.repository_ids, [activeId]);
  }
  assertFailedRefresh(await refresh(kind, [`github:codeowners/${archivedId}`], credentials),
    `GET /repositories/${archivedId}: HTTP 403`);
  assertFailedRefresh(await refresh(kind, [active], {
    ...credentials, installationId: String(installationId + 1),
  }), 'GitHub App installation token: HTTP 404');
});

test('an invalid token fails the refresh with GitHub HTTP status', async () => {
  const messages = await refresh('repository', [`github:repo/${activeId}`], { token: 'unknown-test-token' });
  assertFailedRefresh(messages, `GET /repositories/${activeId}: HTTP 401`);
});

test('a listing GitHub answers with 404 fails the read', async () => {
  // GitHub answers 404 for a wrong name, and for a credential that lost access.
  const server = await serve(() => ({ status: 404, body: { message: 'Not Found' } }));
  try {
    for (const [kind, listing] of [['repository', 'repos'], ['codeowners', 'repos'], ['installation', 'installations']]) {
      const { messages } = await exchange({ type: 'command', command: 'resync', command_id: 'cmd_all', kinds: [kind] },
        { token }, server.url);
      assert.deepEqual(messages.map((m) => m.type), ['ack', 'complete'], kind);
      assert.match(messages.at(-1).errors[0].message, new RegExp(`GET /orgs/${org}/${listing}: HTTP 404`));
    }
  } finally {
    await server.close();
  }
});

test("GitHub's published answers become records of every kind", async () => {
  const server = await serve((method, url) => example(method, new URL(url, 'http://github').pathname));
  const { total_count: _, installations: [installation] } = example('GET', '/orgs/o/installations').body;
  const repository = example('GET', '/orgs/o/repos').body[0];
  const missing = `github:installation/${installation.id + 1}`;
  try {
    const read = async (kind, config = {}) => {
      const { messages } = await exchange({ type: 'command', command: 'resync', command_id: 'cmd_all', kinds: [kind] },
        { token, ...config }, server.url);
      assert.equal(messages.at(-1).status, 'succeeded', JSON.stringify(messages.at(-1)));
      return messages.filter((m) => m.type === 'record').map((m) => [m.externalId, m.data]);
    };
    assert.deepEqual(await read('repository'), [[`github:repo/${repository.id}`, {
      id: repository.id, name: repository.name, archived: false, default_branch_protected: example('GET', '/repos/o/r/branches/main').body.protected, admins: ['octocat'],
    }]]);
    assert.deepEqual(await read('repository-inventory', { inventory: ['repository-inventory'] }),
      [[`github:repo/${repository.id}`, {
        id: repository.id, path: repository.full_name, web_url: repository.html_url,
      }]]);
    assert.deepEqual(await read('installation'), [[`github:installation/${installation.id}`, {
      id: installation.id, app_slug: installation.app_slug, repository_selection: installation.repository_selection,
      repositories: [repository.name],
    }]]);
    assertRefresh(await refresh('installation', [missing], { token }, server.url), 'installation', [], [missing]);
    const app = example('GET', '/apps/x').body;
    assert.deepEqual(await read('app'), [[`github:app/${installation.app_slug}`,
      { slug: app.slug, owner: app.owner.login, permissions: app.permissions }]]);
    const runs = await read('workflow-runs', { actions: { repos: ['octo-repo'] } });
    assert.deepEqual(runs.map(([, data]) => data.path),
      example('GET', '/repos/o/r/actions/workflows').body.workflows.map((w) => w.path));
    assert.deepEqual(server.wrong, []);
  } finally {
    await server.close();
  }
});

test('installation selectors and explicit app IDs retain their record shapes', async () => {
  // Emulate does not currently expose seeded apps through the org installation listing.
  const server = createServer((req, res) => {
    const path = new URL(req.url, 'http://localhost').pathname;
    const responses = {
      [`/orgs/${org}/installations`]: { installations: [{ id: 7, app_slug: 'scanner', repository_selection: 'selected' }] },
      '/user/installations/7/repositories': { repositories: [{ name: 'active' }] },
      '/apps/scanner': { slug: 'scanner', owner: { login: org }, permissions: { contents: 'read' } },
    };
    const body = responses[path];
    res.writeHead(body ? 200 : 404, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify(body ?? {}));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const url = `http://127.0.0.1:${server.address().port}`;
    const id = 'github:installation/7';
    const expected = { id: 7, app_slug: 'scanner', repository_selection: 'selected', repositories: ['active'] };
    assertRefresh(await refresh('installation', [id], { token }, url, { app: 'scanner' }), 'installation', [[id, expected]]);
    assertRefresh(await refresh('installation', [id], { token }, url, { app: 'other' }), 'installation', [], [id]);
    const app = 'github:app/scanner';
    assertRefresh(await refresh('app', [app], { token }, url), 'app', [[app, {
      slug: 'scanner', owner: org, permissions: { contents: 'read' },
    }]]);
  } finally {
    await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  }
});

const templates = { create: { repository: `${org}/active`, ref: 'trunk', path: 'skeleton', team: { input: 'owner' } } };
const binaryFile = Buffer.from([0xff, 0x00, 0x89, 0x50]);

/** One action command. `entity` and `identity` are what Seikika sends for any action. */
async function act(command, inputs, extra = {}, credentials = {}) {
  const { registration, messages } = await exchange({
    type: 'command', command, command_id: `cmd_${command}`, action: 'create', action_version: 'v1',
    entity: { id: 'template:create' }, identity: { mode: 'service', principal: 'user:ann' }, inputs, ...extra,
  }, { token, inventory: false, templates, ...credentials }, checked.url);
  assert.deepEqual(registration.capabilities.actions, { create: { preview: true, cancel: false } });
  return messages.at(-1);
}

async function writeTemplate(files) {
  for (const [path, content] of Object.entries(files)) {
    await api(`${activeRepo}/contents/skeleton/${path}`, 'PUT', {
      message: `Add ${path}`, content: Buffer.from(content).toString('base64'),
    });
  }
}

const createdFile = async (path) =>
  Buffer.from((await api(`/repos/${org}/ledger/contents/${path}`)).content, 'base64');

test('a run creates the previewed repository, and a refresh reads its template back', async () => {
  await api(`/orgs/${org}/teams`, 'POST', { name: 'payments' });
  await writeTemplate({
    'README.md': '# ${{ values.name }}\n${{ secrets.KEPT }}\n',
    'docs/${{ values.name }}.md': 'port ${{ values.port }}\n',
    'logo.png': binaryFile,
  });
  const inputs = { name: 'ledger', owner: 'payments', port: 8080 };
  const preview = await act('preview', inputs);
  assert.equal(preview.blockers, undefined);
  assert.deepEqual(preview.effects[1].after.files.toSorted(),
    ['.seikika-template.json', 'README.md', 'docs/ledger.md', 'logo.png']);

  // The template moves on after the preview: the run still creates what was confirmed.
  await writeTemplate({ 'later.md': 'added after the preview' });
  const run = await act('run', inputs, { run_id: 'run_1', plan: preview.plan, confirmed_effects: preview.effects });
  assert.equal(run.status, 'succeeded', JSON.stringify(run));
  assert.deepEqual(run.effects, preview.effects);
  assert.equal(String(await createdFile('README.md')), '# ledger\n${{ secrets.KEPT }}\n');
  assert.equal(String(await createdFile('docs/ledger.md')), 'port 8080\n');
  assert.deepEqual(await createdFile('logo.png'), binaryFile);
  await assert.rejects(createdFile('later.md'), /HTTP 404/);

  const messages = await refresh('generated-repository', [run.outputs.generatedId, `github:generated/${activeId}`],
    { token, templates });
  const records = messages.filter((m) => m.type === 'record');
  assert.deepEqual(records.map((r) => [r.externalId, r.data.template.commit, r.data.values.port]),
    [[run.outputs.generatedId, preview.plan.commit, 8080]]);
  assert.deepEqual(messages.filter((m) => m.type === 'not_found').map((m) => m.externalId),
    [`github:generated/${activeId}`]);
});

test('a preview blocks what would fail, and a run without its preview creates nothing', async () => {
  await api(`/orgs/${org}/teams`, 'POST', { name: 'payments' });
  await writeTemplate({ 'README.md': '${{ values.name }}' });
  const blocked = async (inputs, credentials) => (await act('preview', inputs, {}, credentials)).blockers.join();
  const good = { name: 'ledger', owner: 'payments' };
  assert.match(await blocked({ ...good, name: 'archived' }), /archived already exists/);
  assert.match(await blocked({ ...good, name: '../x' }), /not a repository name/);
  assert.match(await blocked({ ...good, owner: 'nobody' }), /has no team nobody/);
  const missingRef = { templates: { create: { ...templates.create, ref: 'v9' } } };
  assert.match(await blocked(good, missingRef), /was not found/);
  // GitHub.com answers 422 for a ref that does not exist, where Emulate answers 404.
  const server = await serve(async (method, url, body, headers) => (url.endsWith('/commits/v9')
    ? { status: 422, body: { message: 'No commit found for SHA: v9', status: '422' } }
    : forward(github.url)(method, url, body, headers)));
  assert.match(await blocked(good, { ...missingRef, apiUrl: server.url }), /@v9 was not found/);
  await server.close();
  await writeTemplate({ 'filter.md': '${{ values.name | upper }}' });
  assert.match(await blocked(good), /filter\.md: .*is not a plain value/);

  const preview = await act('preview', good, {}, { templates: { create: { ...templates.create, path: '.github' } } });
  for (const plan of [undefined, preview.plan]) {
    const run = await act('run', good, { run_id: 'run_2', plan, confirmed_effects: [] });
    assert.equal(run.status, 'failed');
  }
  await assert.rejects(api(`/repos/${org}/ledger`), /HTTP 404/);
});

test('a run that stops halfway names the repository it left behind', async () => {
  await api(`/orgs/${org}/teams`, 'POST', { name: 'payments' });
  await writeTemplate({ 'README.md': '${{ values.name }}' });
  const server = createServer(async (req, res) => {
    const chunks = await Array.fromAsync(req);
    if (req.method === 'POST' && req.url.endsWith('/git/trees')) {
      res.writeHead(403, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ message: 'Resource not accessible by integration' }));
      return;
    }
    const upstream = await fetch(github.url + req.url, {
      method: req.method, headers: { authorization: req.headers.authorization, 'Content-Type': 'application/json' },
      body: chunks.length ? Buffer.concat(chunks) : undefined,
    });
    res.writeHead(upstream.status, { 'Content-Type': 'application/json' });
    res.end(await upstream.text());
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const inputs = { name: 'ledger', owner: 'payments' };
    const preview = await act('preview', inputs);
    const run = await act('run', inputs, { run_id: 'run_3', plan: preview.plan, confirmed_effects: preview.effects },
      { apiUrl: `http://127.0.0.1:${server.address().port}` });
    assert.equal(run.status, 'failed');
    assert.match(run.errors[0].message, /ledger was created but is incomplete: .*HTTP 403 Resource not accessible/);
    assert.equal(run.outputs.repository, `${org}/ledger`);
  } finally {
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
  }
});
