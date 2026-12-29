// Backstage software templates that change Gitea, Kubernetes and Argo CD, against the real ones of
// harness.sh. The templates are read from a practice GitHub, which needs its packages first:
//   npm --prefix scripts/github-emulate ci --ignore-scripts
//   cargo build -p seikika-connector-github
//   scripts/template-places/harness.sh up
//   node --test scripts/template-places/places.test.mjs
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { request as https } from 'node:https';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { start, token as practice } from '../../examples/create-service/practice-github.mjs';
import { parseMessages } from '../github-emulate/messages.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
const file = execFileSync(`${root}/scripts/template-places/harness.sh`, ['env'], { encoding: 'utf8' }).trim();
const env = Object.fromEntries(readFileSync(file, 'utf8').trim().split('\n').map((line) => line.split(/=(.*)/s)));
const ca = readFileSync(env.KUBERNETES_CA, 'utf8');
/** Each run has names of its own, so that the places can be used again. */
const own = `t${randomBytes(3).toString('hex')}`;
const gitea = new URL(env.GITEA_URL).host;

const settings = {
  gitea: { url: env.GITEA_URL, token: env.GITEA_TOKEN, org: own },
  argocd: { main: { url: env.ARGOCD_URL, token: env.ARGOCD_TOKEN } },
  kubernetes: { main: { url: env.KUBERNETES_URL, token: env.KUBERNETES_TOKEN, ca } },
};

async function api(path, method = 'GET', body = undefined) {
  const answer = await fetch(`${env.GITEA_URL}/api/v1${path}`, {
    method, headers: { authorization: `token ${env.GITEA_TOKEN}`, 'content-type': 'application/json' }, body: body && JSON.stringify(body),
  });
  const text = await answer.text();
  return { status: answer.status, body: answer.headers.get('content-type')?.includes('json') ? JSON.parse(text) : text };
}

/** Ask the cluster itself. */
const cluster = (path, method = 'GET', body = undefined) => new Promise((resolve, reject) => {
  const asked = https(`${env.KUBERNETES_URL}${path}`, { method, ca, headers: { authorization: `Bearer ${env.KUBERNETES_TOKEN}`, 'content-type': 'application/json' } }, async (answer) => {
    const text = Buffer.concat(await Array.fromAsync(answer)).toString();
    resolve({ status: answer.statusCode, body: JSON.parse(text) });
  });
  asked.on('error', reject);
  asked.end(body && JSON.stringify(body));
});

const github = { url: undefined, close: undefined };

/** Publish a template on a practice GitHub of its own. */
async function publish(steps, { parameters = {}, files = {}, output = {} } = {}) {
  github.close?.();
  const directory = mkdtempSync(join(tmpdir(), 'seikika-places-'));
  const template = {
    apiVersion: 'scaffolder.backstage.io/v1beta3', kind: 'Template', metadata: { name: 'service' },
    spec: { type: 'service', owner: 'platform', parameters: [{ properties: parameters }], steps, output },
  };
  for (const [path, content] of Object.entries({ 'template.yaml': JSON.stringify(template), ...files })) {
    mkdirSync(dirname(join(directory, path)), { recursive: true });
    writeFileSync(join(directory, path), content, { mode: path.endsWith('.sh') ? 0o755 : 0o644 });
  }
  try {
    Object.assign(github, await start(0, { repository: 'templates', directory }));
  } finally {
    rmSync(directory, { recursive: true });
  }
}

async function connector(command, { options, ...more } = {}) {
  const config = {
    org: 'acme', apiUrl: github.url, token: practice, inventory: false,
    templates: { create: { repository: 'acme/templates', ref: 'v1.0.0', template: 'template.yaml', ...options } }, ...settings, ...more,
  };
  const stdout = await new Promise((resolve, reject) => {
    const child = execFile(`${root}/target/debug/seikika-connector-github`, { env: { SEIKIKA_CONNECTOR_CONFIG: JSON.stringify(config) }, timeout: 60_000 }, (error, out, stderr) => (
      error ? reject(new Error(stderr, { cause: error })) : resolve(out)));
    child.stdin.end(`${JSON.stringify({ type: 'command', command_id: 'cmd_1', ...command })}\n`);
  });
  for (const { token } of [settings.gitea, settings.argocd.main, settings.kubernetes.main]) assert.ok(!stdout.includes(token), 'a token is shown');
  return parseMessages(stdout);
}

async function act(command, inputs, extra = {}, more = {}) {
  const messages = await connector({
    command, action: 'create', action_version: 'v1', entity: { id: 'template:create' },
    identity: { mode: 'service', principal: 'user:ann' }, inputs, ...extra,
  }, more);
  return messages.at(-1);
}

const confirmed = (preview) => ({ run_id: 'run_1', plan: preview.plan, confirmed_effects: preview.effects });

/** Preview, then confirm what the preview showed. */
async function both(inputs, more) {
  const preview = await act('preview', inputs, {}, more);
  assert.equal(preview.blockers, undefined, JSON.stringify(preview.blockers));
  const run = await act('run', inputs, confirmed(preview), more);
  assert.equal(run.status, 'succeeded', JSON.stringify(run));
  return { preview, run };
}

const resources = (preview) => preview.effects.map((e) => [e.operation, e.resource]);
const picker = { repoUrl: { type: 'string', 'ui:field': 'RepoUrlPicker', 'ui:options': { allowedHosts: [gitea] } } };
const repoUrl = '${{ parameters.repoUrl }}';
const manifest = (kind, name, more = {}) => ({ apiVersion: 'v1', kind, metadata: { name, ...(kind !== 'Namespace' && { namespace: own }) }, ...more });
const fill = { id: 'fetch', action: 'fetch:template', input: { url: './skeleton', values: { name: 'ledger' } } };
const skeleton = {
  'skeleton/catalog-info.yaml': 'apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: ${{ values.name }}\nspec:\n  owner: a\n',
  'skeleton/deploy/map.yaml': `apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: \${{ values.name }}\n  namespace: ${own}\n`,
  'skeleton/bin/start.sh': '#!/bin/sh\necho ${{ values.name }}\n',
};

before(async () => {
  assert.equal((await api('/orgs', 'POST', { username: own })).status, 201);
  assert.equal((await cluster('/api/v1/namespaces', 'POST', manifest('Namespace', own))).status, 201);
});

after(() => github.close?.());

test('a template publishes to Gitea and deploys it with Argo CD', async () => {
  await publish([
    fill,
    { id: 'publish', action: 'publish:gitea', input: { repoUrl, description: 'A ledger', defaultBranch: 'trunk', gitCommitMessage: 'Start', gitAuthorName: 'Ann' } },
    { id: 'deploy', action: 'argocd:create-resources', input: { appName: `${own}-ledger`, argoInstance: 'main', namespace: own, repoUrl: '${{ steps.publish.output.remoteUrl }}', path: 'deploy', labelValue: 'ledger' } },
    { id: 'register', action: 'catalog:register', input: { repoContentsUrl: '${{ steps.publish.output.repoContentsUrl }}', catalogInfoPath: '/catalog-info.yaml' } },
  ], { parameters: picker, files: skeleton, output: { commit: '${{ steps.publish.output.commitHash }}', entity: '${{ steps.register.output.entityRef }}', info: '${{ steps.register.output.catalogInfoUrl }}' } });
  const { preview, run } = await both({ repoUrl: 'ledger' });
  const slug = `${own}/ledger`;
  assert.deepEqual(resources(preview), [
    ['create', `gitea:repository/${slug}`], ['create', `gitea:contents/${slug}`],
    ['create', `argocd:main/project/${own}-ledger`], ['create', `argocd:main/application/${own}-ledger`],
  ]);
  const [{ body: made }, { body: [commit] }, { body: tree }] = await Promise.all([
    api(`/repos/${slug}`), api(`/repos/${slug}/commits`), api(`/repos/${slug}/git/trees/trunk?recursive=true`),
  ]);
  assert.deepEqual([made.default_branch, made.private, made.description], ['trunk', false, 'A ledger']);
  assert.deepEqual(
    [run.outputs.commit, run.outputs.entity, run.outputs.info, run.outputs.generatedId, run.outputs.repository],
    [commit.sha, 'component:default/ledger', `${env.GITEA_URL}/${slug}/src/branch/trunk/catalog-info.yaml`, `gitea:generated/${made.id}`, slug],
  );
  assert.deepEqual([commit.commit.author.name, commit.commit.message.trim()], ['Ann', 'Start\n\nSeikika-Run: run_1\nRequested-By: user:ann']);
  assert.deepEqual(Object.fromEntries(tree.tree.filter((e) => e.type === 'blob').map((e) => [e.path, e.mode])), {
    '.seikika-template.json': '100644', 'bin/start.sh': '100755', 'catalog-info.yaml': '100644', 'deploy/map.yaml': '100644',
  });

  const { body: { spec, metadata } } = await cluster(`/apis/argoproj.io/v1alpha1/namespaces/argocd/applications/${own}-ledger`);
  assert.deepEqual([spec.source.repoURL, spec.source.path, spec.project, spec.destination.namespace, metadata.labels['backstage-name']], [`${env.GITEA_URL}/${slug}.git`, 'deploy', `${own}-ledger`, own, 'ledger']);
  const { body: project } = await cluster(`/apis/argoproj.io/v1alpha1/namespaces/argocd/appprojects/${own}-ledger`);
  assert.deepEqual(project.spec.sourceRepos, [`${env.GITEA_URL}/${slug}.git`]);

  const again = await act('preview', { repoUrl: 'ledger' });
  assert.match(again.blockers.join(), /ledger exists already/);
  const profile = await act('preview', { repoUrl: '.profile' });
  assert.match(profile.blockers.join(), /for the profile of all of/);
  const refreshed = await connector({ command: 'refresh', kind: 'generated-repository', external_ids: [run.outputs.generatedId] });
  assert.equal(refreshed.find((m) => m.type === 'record').data.path, slug);
  const all = await connector({ command: 'resync', kinds: ['generated-repository'] });
  assert.deepEqual(all.filter((m) => m.type === 'record').map((m) => m.externalId), [run.outputs.generatedId]);
});

test('an application that is there stays, and another one of its name stops the run', async () => {
  const input = { appName: `${own}-second`, appNamespace: own, argoInstance: 'main', projectName: `${own}-ledger`, repoUrl: `${env.GITEA_URL}/${own}/ledger.git`, path: 'deploy' };
  await publish([{ id: 'app', action: 'cnoe:create-argocd-app', input: { ...input, path: '${{ parameters.path }}' } }], { parameters: { path: { type: 'string' } } });
  const { preview } = await both({ path: 'deploy' });
  assert.deepEqual(resources(preview), [['create', `argocd:main/application/${own}-second`]]);
  const same = await act('preview', { path: 'deploy' });
  assert.deepEqual([same.blockers, same.effects], [undefined, undefined]);
  assert.match(same.warnings.join(), /exists already, and stays as it is/);
  const other = await act('preview', { path: 'bin' });
  assert.match(other.blockers.join(), /an Argo CD application .*-second already, with other settings/);
});

test('a manifest is applied, checked by the cluster first, and a Secret is not shown', async () => {
  await publish([
    fill,
    { id: 'file', action: 'cnoe:kubernetes:apply', input: { manifestPath: 'deploy/map.yaml', namespaced: true, clusterName: 'main' } },
    { id: 'text', action: 'kube:apply', input: { namespaced: true, manifest: [
      manifest('Secret', 'access', { stringData: { password: 'hush-hush-hush' } }), manifest('ConfigMap', 'own', { data: { level: '${{ parameters.level }}' } }),
      { apiVersion: 'v1', kind: 'ConfigMap', metadata: { generateName: 'job-', namespace: own } },
    ].map((one) => JSON.stringify(one)).join('\n---\n') } },
  ], { parameters: { level: { type: 'string' } }, files: skeleton });
  const { preview, run } = await both({ level: 'one' });
  assert.deepEqual(resources(preview), [
    ['create', `kubernetes:main/v1/ConfigMap/${own}/ledger`], ['create', `kubernetes:main/v1/Secret/${own}/access`],
    ['create', `kubernetes:main/v1/ConfigMap/${own}/own`], ['create', `kubernetes:main/v1/ConfigMap/${own}/job-`],
  ]);
  assert.ok(!JSON.stringify([preview, run]).includes('hush'), 'a secret is shown');
  const maps = `/api/v1/namespaces/${own}/configmaps`;
  assert.equal((await cluster(`${maps}/own`)).body.data.level, 'one');
  assert.equal((await cluster(maps)).body.items.filter((m) => m.metadata.name.startsWith('job-')).length, 1);
  assert.equal(Buffer.from((await cluster(`/api/v1/namespaces/${own}/secrets/access`)).body.data.password, 'base64').toString(), 'hush-hush-hush');
  const second = await act('preview', { level: 'two' });
  assert.deepEqual(second.effects.map((e) => e.operation), ['update', 'update', 'update', 'create']);

  // Someone else removes an object between the preview and the run.
  await cluster(`${maps}/own`, 'DELETE');
  const run2 = await act('run', { level: 'two' }, confirmed(second));
  assert.equal(run2.status, 'failed');
  assert.match(run2.errors[0].message, /changed after the preview; nothing was changed/);
});

test('a cluster refuses in the preview what it would refuse in the run', async () => {
  const apply = (...objects) => publish([{ id: 'apply', action: 'kube:apply', input: { namespaced: true, manifest: objects.map((o) => JSON.stringify(o)).join('\n---\n') } }]);
  await apply(manifest('ConfigMap', 'Not_A_Name'));
  assert.match((await act('preview', {})).blockers.join(), /the cluster main: HTTP 422 .*Not_A_Name/);
  await apply({ ...manifest('Widget', 'a'), apiVersion: 'example.com/v1' });
  assert.match((await act('preview', {})).blockers.join(), /has no kind Widget in example.com\/v1/);

  // An object in a namespace that the same manifest brings.
  await apply(manifest('Namespace', `${own}-new`), { ...manifest('ConfigMap', 'inside'), metadata: { name: 'inside', namespace: `${own}-new` } });
  const { preview } = await both({});
  assert.match(preview.warnings.join(), /cannot check ConfigMap inside yet/);
  assert.equal((await cluster(`/api/v1/namespaces/${own}-new/configmaps/inside`)).status, 200);
});

test('a template changes only the places that the operator names', async () => {
  const kubernetes = { main: { ...settings.kubernetes.main, namespaces: [own] } };
  const blocked = async (inputs, more) => (await act('preview', inputs, {}, more)).blockers?.join();
  await publish([{ id: 'apply', action: 'cnoe:kubernetes:apply', input: { namespaced: true, clusterName: '${{ parameters.cluster }}', manifestObject: manifest('ConfigMap', 'm', { metadata: { name: 'm', namespace: '${{ parameters.namespace }}' } }) } }], { parameters: { cluster: { type: 'string' }, namespace: { type: 'string' } } });
  assert.equal(await blocked({ cluster: 'main', namespace: own }, { kubernetes }), undefined);
  assert.match(await blocked({ cluster: 'main', namespace: 'kube-system' }, { kubernetes }), /in kube-system, and only the namespaces .* are allowed/);
  assert.match(await blocked({ cluster: 'other', namespace: own }, { kubernetes }), /access to other under `kubernetes` \(it has main\)/);

  await publish([{ id: 'publish', action: 'publish:gitea', input: { repoUrl: `${gitea}?owner=\${{ parameters.owner }}&repo=free` } }], { parameters: { owner: { type: 'string' } } });
  assert.match(await blocked({ owner: 'elsewhere' }), /only .* is allowed: add .*elsewhere to the template's `owners`/);
  // An operator writes what the message says, with the port.
  assert.match(await blocked({ owner: `${own}-absent` }, { options: { owners: [`${gitea}/${own}-absent`] } }), /there is no organization/);
  assert.match(await blocked({ owner: own }, { gitea: undefined }), /give the connector access under `gitea`/);
});

test('what a cluster says about a Secret is not repeated', async () => {
  const apply = (more) => publish([{ id: 'apply', action: 'kube:apply', input: { namespaced: true, manifest: JSON.stringify(manifest('Secret', 'wrong', more)) } }]);
  for (const more of [{ stringData: { pin: 987654321 } }, { data: 'hush-987654321' }]) {
    await apply(more);
    const preview = await act('preview', {});
    assert.match(preview.blockers.join(), /the cluster main: HTTP \d+ .*for a Secret/);
    assert.ok(!JSON.stringify(preview).includes('987654321'), JSON.stringify(preview));
  }
});

test('an object that a new namespace brings can be changed in the same run', async () => {
  const space = `${own}-filled`;
  const account = { apiVersion: 'v1', kind: 'ServiceAccount', metadata: { name: 'default', namespace: space }, imagePullSecrets: [{ name: 'registry' }] };
  await publish([
    { id: 'space', action: 'kube:apply', input: { namespaced: false, manifest: JSON.stringify(manifest('Namespace', space)) } },
    { id: 'wait', action: 'debug:wait', input: { seconds: 2 } },
    { id: 'account', action: 'kube:apply', input: { namespaced: true, manifest: JSON.stringify(account) } },
  ]);
  await both({});
  assert.deepEqual((await cluster(`/api/v1/namespaces/${space}/serviceaccounts/default`)).body.imagePullSecrets, [{ name: 'registry' }]);
});

test('an object that kubectl applied loses what the manifest no longer has', async () => {
  const before = JSON.stringify(manifest('ConfigMap', 'moved', { data: { a: '1', b: '2' } }));
  execFileSync('docker', ['exec', '-i', 'seikika-places-k3s', 'kubectl', 'apply', '-f', '-'], { input: before });
  await publish([{ id: 'apply', action: 'cnoe:kubernetes:apply', input: { namespaced: true, manifestObject: manifest('ConfigMap', 'moved', { data: { a: '3' } }) } }]);
  await both({});
  const { body } = await cluster(`/api/v1/namespaces/${own}/configmaps/moved`);
  assert.deepEqual([body.data, body.metadata.annotations], [{ a: '3' }, undefined]);
});

test('the preview sees what earlier steps bring to Argo CD, and what the token may not do', async () => {
  const input = (app, namespace) => ({ appName: `${own}-${app}`, projectName: `${own}-shared`, argoInstance: 'main', namespace, repoUrl: `${env.GITEA_URL}/${own}/ledger.git`, path: 'deploy' });
  const twice = (first, second) => publish([['a', first], ['b', second]].map(([app, namespace]) => ({ id: app, action: 'argocd:create-resources', input: input(app, namespace) })));
  await twice(own, 'other');
  assert.match((await act('preview', {})).blockers.join(), /project .*-shared already, with other settings/);
  const argocd = { main: { ...settings.argocd.main, projectSettings: { clusterResourceBlacklist: [], namespaceResourceBlacklist: [{ kind: 'ConfigMap' }] } } };
  await twice(own, own);
  assert.match((await act('preview', {}, {}, { argocd: { main: { url: env.ARGOCD_URL, token: env.ARGOCD_READER_TOKEN } } })).blockers.join(), /may not create the project/);
  const { preview } = await both({}, { argocd });
  assert.deepEqual(resources(preview).map(([, id]) => id.split('/').slice(1).join('/')), [`project/${own}-shared`, `application/${own}-a`, `application/${own}-b`]);
  const again = await act('preview', {}, {}, { argocd });
  assert.deepEqual([again.blockers, again.effects], [undefined, undefined]);
});

test('two hosts can have a repository of one name', async () => {
  const input = (host, owner) => ({ repoUrl: `${host}?owner=${owner}&repo=mirror` });
  await publish([
    fill,
    { id: 'gitea', action: 'publish:gitea', input: input(gitea, '${{ parameters.owner }}') },
    { id: 'push', action: 'github:repo:push', input: input('github.com', '${{ parameters.owner }}') },
  ], { parameters: { owner: { type: 'string' } }, files: skeleton });
  // An earlier run of these tests may have made it.
  assert.ok([201, 422].includes((await api('/orgs', 'POST', { username: 'acme' })).status));
  // GitHub has no acme/mirror, and the one in Gitea does not stand in for it.
  const preview = await act('preview', { owner: 'acme' }, {}, { options: { owners: [`${gitea}/acme`] } });
  assert.match(preview.blockers.join(), /acme\/mirror does not exist/);
});

test('a change whose answer is lost is reported', async () => {
  const cut = createServer(async (request, response) => {
    const body = Buffer.concat(await Array.fromAsync(request));
    const answer = await fetch(env.GITEA_URL + request.url, { method: request.method, headers: { authorization: request.headers.authorization, 'content-type': 'application/json' }, body: request.method === 'GET' ? undefined : body });
    if (request.method === 'POST') return void request.socket.destroy();
    response.writeHead(answer.status, { 'content-type': answer.headers.get('content-type') ?? 'text/plain' });
    response.end(Buffer.from(await answer.arrayBuffer()));
  });
  await new Promise((ok) => cut.listen(0, '127.0.0.1', ok));
  const at = `127.0.0.1:${cut.address().port}`;
  try {
    await publish([fill, { id: 'publish', action: 'publish:gitea', input: { repoUrl: `${at}?owner=${own}&repo=lost` } }], { files: skeleton });
    const more = { gitea: { ...settings.gitea, url: `http://${at}` } };
    const preview = await act('preview', {}, {}, more);
    const run = await act('run', {}, confirmed(preview), more);
    assert.equal((await api(`/repos/${own}/lost`)).status, 200);
    assert.match(run.errors[0].message, /the change may have been made.*already made.*lost.*\(it is not known whether this was made\)/);
    assert.equal(run.effects.length, 1);
  } finally {
    cut.closeAllConnections();
    cut.close();
  }
});

test('a run that Argo CD refuses says what was made before', async () => {
  await publish([
    fill,
    { id: 'publish', action: 'publish:gitea', input: { repoUrl: `${gitea}?owner=${own}&repo=partial` } },
    { id: 'deploy', action: 'argocd:create-resources', input: { appName: `${own}-partial`, argoInstance: 'main', namespace: own, repoUrl: '${{ steps.publish.output.remoteUrl }}', path: 'no-such-directory' } },
  ], { files: skeleton });
  const preview = await act('preview', {});
  assert.equal(preview.blockers, undefined);
  const run = await act('run', {}, confirmed(preview));
  assert.equal(run.status, 'failed');
  const said = run.errors[0].message;
  assert.match(said, /Argo CD main: HTTP 400/);
  assert.match(said, /already made, and are not undone: .*Create the public repository .*partial.*Create the project/);
});
