import assert from 'node:assert/strict'
import test from 'node:test'
import { Journal, pin } from './alternatives/observation.mjs'
import { corpus } from './alternatives/corpus.mjs'
import { compareDesigns, coverageDecision } from './alternatives/compare.mjs'

const [{ input }] = corpus()
const comparison = compareDesigns()
const { meta, facts } = input
const sample = { meta, facts }

test('identity is local to an issuer and survives retries, reordering and caller mutation', () => {
  const journal = new Journal()
  const copy = structuredClone(sample)
  assert.equal(journal.observe(copy), 'accepted')
  copy.facts.coverage = 100
  assert.equal(journal.observe(sample), 'retry')
  assert.throws(() => journal.observe(copy), /conflict/)
  for (const change of [{ subject: 'other' }, { time: '2026-01-01T00:03:00.000Z' },
    { digest: 'a'.repeat(64) }, { type: 'org.example.other' }]) {
    assert.throws(() => journal.observe({ meta: { ...meta, ...change }, facts }), /conflict/)
  }
  for (const change of [{ source: 'urn:lab:other' }, { id: 'new-run' }]) {
    assert.equal(journal.observe({ meta: { ...meta, ...change }, facts }), 'accepted')
  }
  assert.equal(journal.size, 3)
})

test('the append-only subset rejects extra powers and nonportable values before writing', () => {
  const journal = new Journal()
  for (const change of [{ delete: true }, { snapshot: [] }, { decision: 'pass' },
    { meta: { ...meta, mode: 'replace' } }, { meta: { ...meta, time: 'yesterday' } },
    { meta: { ...meta, digest: 'bad' } }, { meta: { ...meta, source: '' } },
    { facts: null }, { facts: { x: [undefined] } }, { facts: { x: Infinity } },
    { facts: { x: 2 ** 53 } }, { facts: { x: -0 } }, { facts: {} }]) {
    assert.throws(() => journal.observe({ ...sample, ...change }))
  }
  assert.equal(journal.size, 0)
})

test('transport integrity precedes parsing and is independent of the source digest', () => {
  const packet = Buffer.from('packet')
  const read = pin(packet)
  assert.throws(() => read(Buffer.from('changed'), () => assert.fail('parsed')), /pin mismatch/)
  assert.equal(read(packet, () => 'parsed'), 'parsed')
})

test('the four designs retain different capabilities on the same inputs', () => {
  const { designs, samples, cases } = comparison
  assert.deepEqual(samples.map(s => s.facts.coverage), [76, 82, 91])
  assert.deepEqual(cases.map(c => c.name), ['coverage-76', 'coverage-82', 'coverage-91',
    'ai', 'human', 'telemetry', 'compliance', 'dependencies', 'actions', 'derived',
    'long-running', 'incremental', 'privacy', 'expiry'])
  assert.deepEqual(designs.map(d => d.wrongReader), [true, false, false, false])
  assert.deepEqual(designs.map(d => [d.name, d.reproject, d.parserFree, d.signed, d.wrongFacts]), [
    ['Native', true, false, false, false],
    ['Normalized', false, true, false, true],
    ['Attestation', false, true, true, true],
    ['Hybrid', true, true, false, true],
  ])
  assert(designs.every(d => d.roundTrips === cases.length && d.bytes > 0))
})

test('an older evaluator refuses unknown units and semantics', () => {
  assert.throws(() => coverageDecision({ meta: { ...meta, type: 'org.example.coverage.v2' }, facts }), /unsupported/)
  for (const value of [true, '76', null, -1, 101, NaN]) {
    assert.throws(() => coverageDecision({ meta, facts: { coverage: value } }))
  }
  assert.throws(() => coverageDecision({ meta, facts: { ...facts, unit: 'fraction' } }))
})

test('replay and retention are independent from authentication and projection accuracy', () => {
  for (const row of comparison.designs) {
    assert.equal(row.privateRetained, row.reproject)
    assert.equal(row.checkedRead, row.reproject ? 'verified' : 'unknown')
    const expectedCheck = row.wrongFacts ? 'mismatch' : 'verified'
    assert.equal(row.badRead, row.reproject ? expectedCheck : 'unknown')
    if (row.name === 'Hybrid') assert.equal(row.afterExpiry, 'unknown')
  }
})

test('transport size checks include sidecars and run before decoding', () => {
  const packet = Buffer.of(1)
  const oversized = Buffer.alloc(1024 * 1024 + 1)
  assert.throws(() => pin(oversized), /size limit/)
  assert.throws(() => pin(packet)(packet, () => assert.fail('parsed'), oversized), /size limit/)
})

test('typed writers cannot convert invalid data to a meaningful null or zero', async () => {
  const { generateKeyPairSync } = await import('node:crypto')
  const keys = generateKeyPairSync('ed25519')
  for (const name of ['attestation', 'hybrid', 'normalized']) {
    const { encode } = await import('./alternatives/' + name + '.mjs')
    for (const approved of [undefined, Infinity, NaN, -0]) {
      assert.throws(() => encode({ ...input, facts: { approved } }, keys), name)
    }
  }
})

test('a previously verified blob is independent of the sender buffer', async () => {
  const { encode, decode } = await import('./alternatives/hybrid.mjs')
  const bundle = encode(input)
  const result = decode(bundle)
  bundle.sidecar.fill(0)
  assert(result.native.equals(input.native))
})

test('a green local trial can never establish adoption or authorize inventory changes', async () => {
  const { qualify } = await import('./alternatives/qualifications.mjs')
  const { designs, cases } = comparison
  const input = {
    designs, cases, shadow: [], sites: [], scenarios: [], interop: { matrix: [], minors: [] },
    recovery: {}, model: {}, operators: 99,
  }
  const rows = qualify(input)
  assert.equal(new Set(rows.map(row => row.name)).size, 24)
  assert.equal(rows.filter(row => row.dimension === 'Adoption' && !row.exercised).length, 4)
  assert(!rows.some(row => row.name.includes('delete') || row.name.includes('replace')))
  const state = name => rows.find(row => row.name === name).exercised
  assert(state('observation-semantics'))
  assert(!state('observation-operations'))
  assert(!state('delivery-interoperability'))
  assert(!state('delivery-operations'))
  assert(!state('native-security'))
  assert(!state('signature-semantics'))
})

test('a correction preserves both decisions and counts one execution under both schemas', () => {
  for (const d of comparison.designs) {
    assert.deepEqual(d.correction, {
      executions: 1, original: 'pass', revised: 'fail', oldReader: 'unknown', afterWithdrawal: 'unknown',
    })
  }
})
