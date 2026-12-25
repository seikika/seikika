// Create a service through a served portal and the practice GitHub: preview, a refused approval,
// an approval, the new repository, and its entry in the catalog. It needs no account or network.
//   node examples/create-service/acceptance.mjs [--browser]
// --browser also walks the guide in Chromium, and saves screenshots to $SCREENSHOTS if it is set.
import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { start, token } from './practice-github.mjs';

const portal = fileURLToPath(new URL('.', import.meta.url));
const bin = resolve(process.env.SEIKIKA_BIN_DIR ?? fileURLToPath(new URL('../../target/debug', import.meta.url)));
const work = await mkdtemp(join(tmpdir(), 'create-service-'));
const github = await start();
const log = [];
const state = { server: undefined, origin: '' };
const template = 'template:create-service';

async function freePort() {
  const socket = createServer();
  await new Promise((ok) => socket.listen(0, '127.0.0.1', ok));
  const { port } = socket.address();
  await new Promise((ok) => socket.close(ok));
  return port;
}

async function until(what, attempt, tries = 150) {
  for (let i = 0; i < tries; i++) {
    const found = await attempt();
    if (found) return found;
    await new Promise((ok) => setTimeout(ok, 200));
  }
  throw new Error(`timed out waiting for ${what}`);
}

async function call(who, method, path, body) {
  return until(`${method} ${path}`, async () => {
    const response = await fetch(state.origin + path, {
      method,
      headers: { 'x-seikika-user': who, 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
    }).catch(() => undefined);
    const answer = await response?.json().catch(() => undefined);
    // A new snapshot was being published, and nothing was done: ask again.
    return answer?.code === 'snapshot-not-ready' ? undefined : answer;
  });
}

async function serve() {
  const port = await freePort();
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
    return (await call('ann', 'GET', `/v1/entities/${template}`)).fields?.commit;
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

const preview = (inputs) => call('ann', 'POST', '/v1/actions/create-service/previews', { entity: template, inputs });
const request = (inputs, confirm_token) =>
  call('ann', 'POST', '/v1/actions/create-service/runs', { entity: template, inputs, confirm_token });
const repositories = async () => (await github.api('/orgs/acme/repos')).map((r) => r.name).sort();
const finished = (id) => until(`run ${id}`, async () => {
  const run = await call('ann', 'GET', `/v1/runs/${id}`);
  return ['succeeded', 'failed', 'unverified', 'timed_out'].includes(run.state) && run;
});
const file = async (name, path) =>
  Buffer.from((await github.api(`/repos/acme/${name}/contents/${path}`)).content, 'base64').toString();

async function createsAService() {
  const inputs = { name: 'ledger', description: 'Records every payment.', owner: 'checkout' };
  const shown = await preview(inputs);
  assert.deepEqual(shown.blockers, [], JSON.stringify(shown));
  assert.deepEqual(shown.effects.map((e) => [e.operation, e.resource]), [
    ['create', 'github:repository/acme/ledger'],
    ['create', 'github:contents/acme/ledger'],
    ['grant', 'github:team/acme/checkout'],
  ]);
  assert.equal(shown.effects[1].after.commit, github.commit);
  assert.equal(shown.approval.required, true);
  assert.deepEqual(await repositories(), ['service-template'], 'a preview creates nothing');

  const run = await request(inputs, shown.confirm_token);
  assert.equal(run.state, 'awaiting_approval', JSON.stringify(run));
  for (const who of ['ann', 'carol']) {
    const refused = await call(who, 'POST', `/v1/runs/${run.id}/approvals`, {});
    assert.equal(refused.code, 'not-an-approver', JSON.stringify(refused));
  }
  assert.deepEqual(await repositories(), ['service-template'], 'an unapproved request creates nothing');

  await call('bob', 'POST', `/v1/runs/${run.id}/approvals`, {});
  const done = await finished(run.id);
  assert.equal(done.state, 'succeeded', JSON.stringify(done));
  assert.equal(done.verification.held_before, false);
  assert.equal(done.outputs.repository, 'acme/ledger');

  assert.match(await file('ledger', 'README.md'), /^# ledger\n\nRecords every payment\./);
  assert.equal(await file('ledger', '.github/CODEOWNERS'), '* @acme/checkout\n');
  assert.match(await file('ledger', '.github/workflows/ci.yml'), /ci-\$\{\{ github\.ref \}\}/);
  assert.equal(JSON.parse(await file('ledger', 'package.json')).name, 'ledger');
  const { commit } = await github.api('/repos/acme/ledger/commits/main');
  assert.match(commit.message, new RegExp(`Seikika-Run: ${run.id}\nRequested-By: user:ann`));
  const access = await github.api('/orgs/acme/teams/checkout/repos');
  assert.deepEqual(access.map((r) => [r.name, r.permissions?.maintain]), [['ledger', true]]);

  const { fields } = await call('ann', 'GET', '/v1/entities/service:ledger');
  assert.equal(fields.description, 'Records every payment.');
  assert.equal(fields.ownership.owner, 'group:checkout');
  assert.equal(fields.templateVersion, 'v1.0.0');
  assert.equal(fields.templateCommit, github.commit);
  console.log('ok: ann requested ledger, bob approved it, and the catalog lists it');
}

/** The new repository's own tests pass, so its first CI run has a working service to test. */
async function theServiceWorks() {
  const checkout = join(work, 'ledger');
  const { tree } = await github.api('/repos/acme/ledger/git/trees/main?recursive=1');
  for (const { path } of tree.filter((e) => e.type === 'blob')) {
    await mkdir(dirname(join(checkout, path)), { recursive: true });
    await writeFile(join(checkout, path), await file('ledger', path));
  }
  await promisify(execFile)('npm', ['test'], { cwd: checkout, timeout: 60_000 });
  console.log("ok: the new repository's own tests pass");
}

async function refusesWhatCannotWork() {
  const taken = await preview({ name: 'ledger', description: 'Again.', owner: 'checkout' });
  assert.match(taken.blockers.join(), /acme\/ledger already exists/);
  assert.equal(taken.confirm_token, null);
  const invalid = await preview({ name: 'Bad Name', description: 'a "quote"', owner: 'nobody' });
  assert.equal(invalid.code, 'invalid-inputs', JSON.stringify(invalid));
  console.log('ok: a taken name and invalid inputs are refused before anything is created');
}

/** The template moves while a request waits: the approver saw something else, so it must not run. */
async function refusesAMovedTemplate() {
  const inputs = { name: 'refunds', description: 'Pays customers back.', owner: 'platform' };
  const before = await repositories();
  const run = await request(inputs, (await preview(inputs)).confirm_token);
  assert.equal(run.state, 'awaiting_approval', JSON.stringify(run));
  await github.api('/repos/acme/service-template/git/refs/tags/v1.0.0', 'DELETE');
  await github.publish(github.files.filter((f) => f.path !== 'package.json'), 'v1.0.0');
  await call('bob', 'POST', `/v1/runs/${run.id}/approvals`, {});
  const done = await finished(run.id);
  assert.equal(done.state, 'failed', JSON.stringify(done));
  assert.match(done.error, /preview_stale/);
  assert.deepEqual(await repositories(), before);
  console.log('ok: a request approved after the template moved creates nothing');
}

/** A full read finds the service again, so the catalog does not depend on the run. */
async function survivesARestart() {
  await stop();
  await serve();
  const found = await until('the service after a restart', async () =>
    (await call('ann', 'GET', '/v1/entities/service:ledger')).fields?.repository);
  assert.equal(found, 'acme/ledger');
  console.log('ok: a restarted portal reads the service back from GitHub');
}

try {
  await serve();
  await createsAService();
  await theServiceWorks();
  await refusesWhatCannotWork();
  if (process.argv.includes('--browser')) {
    const { createInBrowser } = await import('./browser.mjs');
    await createInBrowser(state.origin, 'quotes', process.env.SCREENSHOTS);
    console.log('ok: the same request, approval and catalog entry work in a browser');
  }
  await refusesAMovedTemplate();
  await survivesARestart();
  assert.ok(!Buffer.concat(log).toString().includes(token), 'the GitHub token is in the server log');
  console.log('Create a service: all checks passed');
} catch (error) {
  console.error(Buffer.concat(log).toString().slice(-4000));
  throw error;
} finally {
  await stop();
  await github.close();
  await rm(work, { recursive: true });
}
