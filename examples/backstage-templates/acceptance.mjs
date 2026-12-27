// Bring a Backstage template to Seikika and use it, with a practice GitHub: import it, serve the
// portal, preview, create the repository and find it in the catalog. No account or network.
//   node examples/backstage-templates/acceptance.mjs [--browser]
// --browser fills in the form in Chromium too, and saves screenshots to $SCREENSHOTS if it is set.
import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { start, token } from '../create-service/practice-github.mjs';

const run = promisify(execFile);
const portal = fileURLToPath(new URL('.', import.meta.url));
const bin = resolve(process.env.SEIKIKA_BIN_DIR ?? fileURLToPath(new URL('../../target/debug', import.meta.url)));
const work = await mkdtemp(join(tmpdir(), 'backstage-templates-'));
const checkout = join(work, 'software-templates');
await cp(join(portal, 'templates'), join(checkout, 'templates'), { recursive: true });
const github = await start(0, { repository: 'software-templates', directory: checkout });
const template = 'template:node-service';
const log = [];
const state = { server: undefined, origin: '' };

async function until(what, attempt, tries = 150) {
  for (let i = 0; i < tries; i++) {
    const found = await attempt();
    if (found) return found;
    await new Promise((ok) => setTimeout(ok, 200));
  }
  throw new Error(`timed out waiting for ${what}`);
}

const call = (method, path, body) => until(`${method} ${path}`, async () => {
  const response = await fetch(state.origin + path, {
    method,
    headers: { 'x-seikika-user': 'ann', 'content-type': 'application/json' },
    body: body && JSON.stringify(body),
  }).catch(() => undefined);
  const answer = await response?.json().catch(() => undefined);
  // A new snapshot was being published, and nothing was done: ask again.
  return answer?.code === 'snapshot-not-ready' ? undefined : answer;
});

/** The portal in seikika.yaml is what the import writes for the templates. */
async function importsTheTemplate() {
  await run('git', ['init', '-q', checkout]);
  await run('git', ['-C', checkout, 'remote', 'add', 'origin', 'git@github.com:acme/software-templates.git']);
  const { stdout, stderr } = await run(join(bin, 'seikika'), ['template', 'import', '--ref', 'v1.0.0', checkout]);
  const { parse } = createRequire(new URL('../../scripts/github-emulate/package.json', import.meta.url))('yaml');
  const kept = await readFile(join(portal, 'seikika.yaml'), 'utf8');
  assert.deepEqual(parse(stdout), parse(kept), 'seikika.yaml is not what `seikika template import` writes');
  assert.match(stderr, /^node-service \(templates\/node-service\/template\.yaml\): runs unchanged/);
  console.log('ok: the import writes the portal in seikika.yaml');
}

async function serve() {
  const socket = createServer();
  await new Promise((ok) => socket.listen(0, '127.0.0.1', ok));
  const { port } = socket.address();
  await new Promise((ok) => socket.close(ok));
  state.origin = `http://127.0.0.1:${port}`;
  state.server = spawn(join(bin, 'seikika'), ['serve', '--listen', `127.0.0.1:${port}`, portal], {
    env: {
      PATH: process.env.PATH,
      HOME: work,
      SEIKIKA_STATE_DIR: join(work, 'state'),
      SEIKIKA_CONNECTORS_DIR: bin,
      SEIKIKA_SECRET_GITHUB_TOKEN: token,
      SEIKIKA_CONNECTOR_CONFIG_OVERRIDES: JSON.stringify({ github: { apiUrl: github.url } }),
    },
  });
  for (const stream of [state.server.stdout, state.server.stderr]) stream.on('data', (d) => log.push(d));
  await until('the template in the catalog', async () => {
    if (state.server.exitCode !== null) throw new Error('the server stopped');
    return (await call('GET', `/v1/entities/${template}`)).fields?.commit;
  });
}

async function stop() {
  if (!state.server || state.server.exitCode !== null) return;
  const exited = new Promise((ok) => state.server.once('exit', ok));
  state.server.kill();
  // Open connections can hold a graceful stop.
  const force = setTimeout(() => state.server.kill('SIGKILL'), 3_000);
  await exited;
  clearTimeout(force);
}

const file = async (name, path) =>
  Buffer.from((await github.api(`/repos/acme/${name}/contents/${path}`)).content, 'base64').toString();
const repositories = async () => (await github.api('/orgs/acme/repos')).map((r) => r.name).sort();

async function createsARepository() {
  const inputs = {
    name: 'ledger', description: 'Records every "payment".', owner: 'group:checkout',
    store: 'postgres', tables: ['accounts', 'entries'], repoUrl: 'ledger',
  };
  const shown = await call('POST', '/v1/actions/node-service/previews', { entity: template, inputs });
  assert.deepEqual(shown.blockers, [], JSON.stringify(shown));
  assert.deepEqual(shown.effects.map((e) => [e.operation, e.resource]), [
    ['create', 'github:repository/acme/ledger'],
    ['update', 'github:topics/acme/ledger'],
    ['create', 'github:contents/acme/ledger'],
    ['update', 'github:branch-protection/acme/ledger/main'],
  ]);
  assert.deepEqual(await repositories(), ['software-templates'], 'a preview creates nothing');

  const submitted = await call('POST', '/v1/actions/node-service/runs', {
    entity: template, inputs, confirm_token: shown.confirm_token,
  });
  assert.ok(submitted.id, JSON.stringify(submitted));
  const { id } = submitted;
  const done = await until(`run ${id}`, async () => {
    const found = await call('GET', `/v1/runs/${id}`);
    return ['succeeded', 'failed', 'unverified', 'timed_out'].includes(found.state) && found;
  });
  assert.equal(done.state, 'succeeded', JSON.stringify(done));
  assert.equal(done.outputs.repository, 'acme/ledger');
  assert.equal(done.outputs.links[0].title, 'Open the repository');

  assert.match(await file('ledger', 'README.md'), /^# Ledger\n\nRecords every "payment"\.\n\nIt keeps its data/);
  assert.equal(JSON.parse(await file('ledger', 'package.json')).name, 'ledger');
  assert.match(await file('ledger', 'catalog-info.yaml'), /project-slug: acme\/ledger[\s\S]*owner: "group:default\/checkout"/);
  assert.match(await file('ledger', 'database/schema.sql'), /create table accounts [\s\S]*create table entries /);
  const listed = await call('GET', '/v1/entities/repository:ledger');
  assert.ok(listed.fields, JSON.stringify([listed, done]));
  const { fields } = listed;
  assert.equal(fields.templateVersion, 'v1.0.0');
  assert.equal(fields.templateCommit, github.commit);
  console.log('ok: ann created ledger from the Backstage template, and the catalog lists it');
}

/** The new repository's own tests pass, so the template wrote a working service. */
async function theServiceWorks() {
  const service = join(work, 'ledger');
  const { tree } = await github.api('/repos/acme/ledger/git/trees/main?recursive=1');
  assert.ok(tree.some((e) => e.path === 'test/ledger.test.mjs'), JSON.stringify(tree));
  for (const { path } of tree.filter((e) => e.type === 'blob')) {
    await mkdir(dirname(join(service, path)), { recursive: true });
    await writeFile(join(service, path), await file('ledger', path));
  }
  await run('npm', ['test'], { cwd: service, timeout: 60_000 });
  console.log("ok: the new repository's own tests pass");
}

async function refusesWhatCannotWork() {
  const inputs = { name: 'ledger', description: 'Again.', owner: 'group:checkout', repoUrl: 'ledger' };
  const taken = await call('POST', '/v1/actions/node-service/previews', { entity: template, inputs });
  assert.match(taken.blockers.join(), /acme\/ledger already exists/);
  const missing = await call('POST', '/v1/actions/node-service/previews', {
    entity: template, inputs: { ...inputs, repoUrl: 'other', store: 'postgres' },
  });
  assert.equal(missing.code, 'invalid-inputs', JSON.stringify(missing));
  console.log('ok: a taken name and a missing conditional answer are refused before anything is created');
}

try {
  await importsTheTemplate();
  await serve();
  await createsARepository();
  await theServiceWorks();
  await refusesWhatCannotWork();
  if (process.argv.includes('--browser')) {
    const { createInBrowser } = await import('./browser.mjs');
    await createInBrowser(state.origin, 'quotes', process.env.SCREENSHOTS);
    assert.match(await file('quotes', 'database/schema.sql'), /create table prices /);
    console.log('ok: the same template works from its form in a browser');
  }
  assert.ok(!Buffer.concat(log).toString().includes(token), 'the GitHub token is in the server log');
  console.log('Backstage templates: all checks passed');
} catch (error) {
  console.error(Buffer.concat(log).toString().slice(-4000));
  throw error;
} finally {
  await stop();
  await github.close();
  await rm(work, { recursive: true });
}
