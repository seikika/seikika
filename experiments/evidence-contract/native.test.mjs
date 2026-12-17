import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { generateKeyPairSync, sign } from 'node:crypto'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { Ledger } from './admission.mjs'
import { digest, intent } from './wire.mjs'

const file = name => readFileSync(new URL(name, import.meta.url), 'utf8')
const adapter = fileURLToPath(new URL('./native.py', import.meta.url))
const revision = 'c52e07336ec9613fc2fb6ce8166acd45c1a3804c'
const captured = Date.parse('2026-12-16T23:00:00Z') / 1000 // fixture clock
const row = (identity, value, at = captured) => ({ id: digest(JSON.stringify(identity)), value, at })

function normalize(kind, source, subject, status) {
  const input = JSON.stringify({ kind, source, captured, subject, status })
  const child = spawnSync('python3', ['-B', adapter], { input, encoding: 'utf8', timeout: 15000 })
  if (child.error) throw child.error
  if (child.status !== 0) throw Error(child.stderr)
  return JSON.parse(child.stdout)
}

// The controller supplies its own roster and expected values, independent of Python.
// The snapshot covers this export only, never all cases, files or workflows upstream.
function pilot(t, kind, subject = 'local') {
  const scope = ['trial', 'repo', 'root', 'shadow', 'offline', kind]
  const { publicKey, privateKey } = generateKeyPairSync('ed25519')
  const trust = [{ producer: kind, scope, key: publicKey, modes: ['snapshot'] }]
  const ledger = new Ledger(':memory:', { now: captured, maxAge: 3600, trust })
  t.after(() => ledger.close())
  let generation = 0
  let view = {}
  return (source, expected, { status, incomplete } = {}) => {
    const ids = expected.map(r => r.id)
    const measurement = 'export-' + ++generation
    const plan = { minor: 0, scope, subject, task: digest(kind), delivery: measurement, generation,
      mode: 'snapshot', parts: [{ producer: kind, measurement, ids }], drops: [] }
    function encode(raw) {
      const data = normalize(kind, raw, subject, status)
      const body = JSON.stringify({ version: [0, 0], requires: [], intent: intent(plan), index: 0,
        status: 'complete', captured, ...data })
      return [{ body, signature: sign(null, Buffer.from(body), privateKey) }]
    }
    if (incomplete) {
      const partial = encode(incomplete)
      assert.throws(() => ledger.accept(plan, partial), assert.AssertionError)
      assert.equal(ledger.history(scope).length, generation - 1)
      assert.deepEqual(ledger.view(scope), view)
    }
    const packets = encode(source)
    assert.equal(ledger.accept(plan, packets), 'accepted')
    view = Object.fromEntries(expected.map(r => [r.id, r.value]))
    assert.deepEqual(ledger.view(scope), view)
    const stored = JSON.parse(ledger.history(scope).at(-1).bodies[0])
    assert.deepEqual(stored.rows, expected)
    assert.equal(stored.extensions.artifact, digest(source))
    if (kind === 'junit') assert.equal(stored.extensions.exit, String(status))
    return () => {
      assert.equal(ledger.accept(plan, packets), 'retry')
      assert.equal(ledger.samples(scope), generation)
      assert.deepEqual(ledger.view(scope), view)
    }
  }
}

function junit(fail) {
  const env = { ...process.env }
  delete env.NODE_TEST_CONTEXT
  const script = `import {describe,it} from 'node:test'
    describe('sample', () => {
      it('one', () => {})
      it('two', () => { if (${fail}) throw Error('red') })
    })`
  const child = spawnSync(process.execPath, ['--test-reporter=junit', '--input-type=module', '-e', script],
    { encoding: 'utf8', env })
  assert.equal(child.status, Number(fail), child.stderr)
  return child.stdout
}

test('JUnit keeps a completed failure visible when the prior passing export retries', t => {
  const publish = pilot(t, 'junit')
  const good = junit(false)
  const one = row(['sample', 'sample', 'one'], 100)
  const two = ['sample', 'sample', 'two']
  const retry = publish(good, [one, row(two, 100)], { status: 0 })
  publish(junit(true), [one, row(two, 0)], { status: 1 })
  retry()
  assert.throws(() => normalize('junit', good.replace('name="two"', 'name="one"'), 'local', 0), /duplicate identity/)
  assert.throws(() => normalize('junit', good, 'local', 1), /suite exit/)
})

test('Qlty SARIF distinguishes a finding, an empty patch and a broken invocation', t => {
  const full = file('../capability-coverage/fixtures/full.sarif')
  const patch = file('../capability-coverage/fixtures/patch.sarif')
  pilot(t, 'sarif', 'full')(full, [row(['qlty', 'ruff:F401', 'dirty.py', 1, 8], 100)])()
  pilot(t, 'sarif', 'patch')(patch, [])()
  const broken = JSON.parse(patch)
  broken.runs[0].invocations[0].executionSuccessful = false
  assert.throws(() => normalize('sarif', JSON.stringify(broken), 'patch'), /scanner failure/)
})

test('npm inventory preserves resolved paths and versions, including the transitive package', t => {
  const source = file('fixtures/playwright-lock.json')
  const packages = JSON.parse(source).packages
  const paths = ['node_modules/playwright', 'node_modules/playwright-core']
  const direct = paths.map(path => row([path, packages[path].version], 100))
  const missing = JSON.parse(source)
  delete missing.packages[paths[1]]
  pilot(t, 'lock')(source, direct, { incomplete: JSON.stringify(missing) })()
  assert.throws(() => normalize('lock', '{"packages":{},"packages":{}}', 'local'), /duplicate key/)
})

test('Actions retains run attempts and update times for one PR head', t => {
  const source = file('./fixtures/actions.json')
  const doc = JSON.parse(source)
  const runs = doc.workflow_runs
  assert.equal(runs.length, 6)
  const direct = runs.map(r => row([r.workflow_id, r.id, r.run_attempt],
    r.conclusion === 'success' ? 100 : 0, Date.parse(r.updated_at) / 1000))
  pilot(t, 'actions', revision)(source, direct)()
  const first = runs[0]
  const failed = { ...first, run_attempt: 2, conclusion: 'failure' }
  const history = { total_count: 2, workflow_runs: [first, failed] }
  pilot(t, 'actions', revision)(JSON.stringify(history), [
    direct[0], row([first.workflow_id, first.id, 2], 0, direct[0].at),
  ])()
  const modified = run => normalize('actions', JSON.stringify({ ...doc, workflow_runs: [...runs.slice(1), run] }), revision)
  assert.throws(() => modified(runs[1]), /duplicate identity/)
  assert.throws(() => modified({ ...first, status: 'queued' }), /unknown result/)
  assert.throws(() => modified({ ...first, head_sha: 'other' }), /wrong revision/)
  runs.pop()
  assert.throws(() => normalize('actions', JSON.stringify(doc), revision), /partial page/)
})
