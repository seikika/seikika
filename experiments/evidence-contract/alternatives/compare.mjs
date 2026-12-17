// One isolated stream per candidate. Use known answers to detect semantic drift.
// A live consumer without those answers cannot infer correctness from a pin.
import assert from 'node:assert/strict'
import { generateKeyPairSync } from 'node:crypto'
import * as native from './native.mjs'
import * as normalized from './normalized.mjs'
import * as attestation from './attestation.mjs'
import * as hybrid from './hybrid.mjs'
import { replayCorrection } from './evolution.mjs'
import { corpus } from './corpus.mjs'
import { Journal, pin } from './observation.mjs'

const candidates = { Native: native, Normalized: normalized, Attestation: attestation, Hybrid: hybrid }

// Second calculation for the controlled one-file example. A verifier with
// no native export cannot make this check, even with a trusted signature.
function checkLines({ native, facts }) {
  if (!native) return 'unknown'
  const counts = Object.fromEntries(native.toString().split('\n').map(line => line.split(':')))
  return Number(counts.LH) * 100 === facts.coverage * Number(counts.LF) ? 'verified' : 'mismatch'
}

function probe(codec, keys, { input, project }) {
  const { publicKey } = keys
  codec.challenge(input, keys, project)
  const bundle = codec.encode(input, keys)
  const read = (b, parser = project, key = publicKey) => codec.decode(b, { publicKey: key }, parser)
  const { packet } = bundle
  assert.throws(() => read({ ...bundle, packet: packet.subarray(0, -1) }))
  const missing = () => { throw new Error('parser unavailable') }
  let parserFree = false
  try {
    assert.deepEqual(read({ packet }, missing).facts, input.facts)
    parserFree = true
  } catch (error) {
    assert.equal(error.message, 'parser unavailable')
  }
  let signed = false
  try {
    read(bundle, project, generateKeyPairSync('ed25519').publicKey)
  } catch (error) {
    assert.match(error.message, /bad signature/)
    signed = true
  }
  // Even a valid signature or perfectly delivered packet may carry a wrong
  // projection. A change from 76 to 100 reverses the decision at 80.
  const bad = codec.encode({ ...input, facts: { coverage: 100 } }, keys)
  const wrongFacts = read(bad).facts.coverage === 100
  const wrongReader = read(bundle, () => ({ coverage: 100 })).facts.coverage === 100
  assert(wrongFacts || wrongReader)
  const journal = new Journal()
  const observation = ({ meta, facts }) => ({ meta, facts })
  journal.observe(observation(read(bundle)))
  const changed = wrongFacts ? read(bad) : read(bundle, () => ({ coverage: 100 }))
  assert.equal(new Journal().observe(observation(changed)), 'accepted')
  assert.equal(coverageDecision(read(bundle)), 'fail')
  assert.equal(coverageDecision(changed), 'pass')
  assert.throws(() => journal.observe(observation(changed)), /conflict/)
  const retained = read(bundle).native
  const reproject = retained !== undefined
  if (retained) {
    // A later policy needs line totals, absent from the original projection.
    const [, total, hit] = /LF:(\d+)\nLH:(\d+)/.exec(retained.toString())
    assert.equal(+total - +hit, 24)
  }
  const checkedRead = checkLines(read(bundle))
  const badRead = checkLines(read(bad))
  const afterExpiry = bad.sidecar ? checkLines(read({ packet: bad.packet })) : undefined
  return { parserFree, signed, wrongFacts, wrongReader, reproject, checkedRead, badRead, afterExpiry }
}

export function coverageDecision({ meta, facts }) {
  assert.equal(meta.type, 'org.example.coverage.v1', 'unsupported semantics')
  const { coverage } = facts
  assert.deepEqual(facts, { coverage })
  assert(Number.isFinite(coverage) && coverage >= 0 && coverage <= 100)
  return coverage >= 80 ? 'pass' : 'fail'
}

function trial(name, codec, cases) {
  const journal = new Journal()
  const keys = generateKeyPairSync('ed25519')
  const evidence = probe(codec, keys, cases[0])
  const correction = replayCorrection(codec, keys, cases[0])
  const samples = []
  let packetBytes = 0
  let detachedBytes = 0
  let privateRetained = false
  for (const { name: label, input, project } of cases) {
    const bundle = codec.encode(input, keys)
    const { packet, sidecar } = bundle
    const verify = pin(packet)
    const decode = verified => codec.decode(verified, { publicKey: keys.publicKey }, project)
    const { native, ...sample } = verify(packet, decode, sidecar)
    assert.deepEqual(sample.meta, input.meta)
    assert.deepEqual(sample.facts, input.facts)
    assert.equal(native !== undefined, evidence.reproject)
    if (native) assert(native.equals(input.native))
    if (label === 'privacy') {
      assert(!JSON.stringify(sample).includes('synthetic-canary'))
      privateRetained = Boolean(native?.includes('synthetic-canary'))
    }
    assert.equal(journal.observe(sample), 'accepted')
    const { meta, facts } = verify(packet, decode, sidecar)
    assert.equal(journal.observe({ meta, facts }), 'retry')
    if (label.startsWith('coverage-')) samples.push(sample)
    packetBytes += packet.length
    detachedBytes += sidecar?.length ?? 0
  }
  assert.deepEqual(samples.map(coverageDecision), ['fail', 'pass', 'pass'])
  assert.equal(journal.size, cases.length)
  return { samples, row: { name, correction, ...evidence, privateRetained, roundTrips: journal.size,
    packetBytes, detachedBytes, bytes: packetBytes + detachedBytes } }
}

export function compareDesigns(extra = []) {
  const cases = [...corpus(), ...extra]
  for (const { project, input } of cases) assert.deepEqual(project(input.native), input.facts)
  const designs = []
  let samples
  for (const [name, codec] of Object.entries(candidates)) {
    const result = trial(name, codec, cases)
    samples ??= result.samples
    assert.deepEqual(result.samples, samples)
    designs.push(result.row)
  }
  return { designs, samples, cases: cases.map(({ name, question }) => ({ name, question })) }
}

if (import.meta.main) console.log(JSON.stringify(compareDesigns().designs, null, 2))
