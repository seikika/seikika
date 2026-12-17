// Each codec runs in its own process with only the NDJSON contract in common.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createPublicKey, generateKeyPairSync, sign } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { canonical, intent, verifyBatch } from './wire.mjs'

const v = JSON.parse(readFileSync(new URL('./vectors.json', import.meta.url)))
const cwd = import.meta.dirname
const target = resolve(cwd, '../../target/evidence-trial')
const keys = v.parts.map(() => generateKeyPairSync('ed25519'))
const encode = (key, type) => key.export({ type, format: 'der' }).toString('base64')
const policy = {
  now: v.now, maxAge: v.maxAge, minor: 2,
  trust: v.parts.map(({ producer }, i) => ({
    producer, scope: v.scope, modes: v.modes, key: encode(keys[i].publicKey, 'spki'),
  })),
}

function requests(minor, mode, empty = false) {
  const parts = (empty ? v.parts.slice(0, 1) : v.parts).map(({ producer, measurement, rows }) =>
    ({ producer, measurement, ids: empty ? [] : rows.map(r => r.id) }))
  const plan = { scope: v.scope, subject: v.subject, task: v.task, delivery: v.delivery,
    generation: v.generation, minor, mode, parts, drops: mode === 'delete' ? parts.flatMap(p => p.ids) : [] }
  return parts.map((_, index) => ({
    op: 'produce', plan, index, captured: v.captured, extensions: v.extensions,
    privateKey: encode(keys[index].privateKey, 'pkcs8'),
    rows: empty ? [] : v.parts[index].rows.toReversed().map(row =>
      mode === 'delete' ? { ...row, value: null } : row),
  }))
}

function run([command, ...args], cases) {
  const input = cases.map(c => (typeof c === 'string' ? c : JSON.stringify(c)) + '\n').join('')
  const output = execFileSync(command, args, { cwd, input, encoding: 'utf8', timeout: 60000,
    maxBuffer: 16 * 1024 * 1024 })
  const results = output.trimEnd().split('\n').map(line => JSON.parse(line))
  assert.equal(results.length, cases.length, 'one response per request')
  return results
}

function signed(body, i = 0) {
  return { body, signature: sign(null, Buffer.from(body), keys[i].privateKey).toString('base64') }
}

function produce(command, batches) {
  const responses = run(command, batches.flat())
  return batches.map(batch => {
    const packets = batch.map(({ plan, index, captured, rows }) => {
      const { ok, body, signature } = responses.shift()
      assert.equal(ok, true)
      const expected = canonical({ version: [0, plan.minor], requires: [], intent: intent(plan),
        index, status: 'complete', captured, rows, extensions: v.extensions })
      assert.deepEqual({ body, signature }, signed(expected, index))
      return { body, signature }
    })
    return { op: 'read', plan: batch[0].plan, policy, packets: packets.reverse() }
  })
}

// Most invalid packets are re-signed so a signature-only reader cannot pass.
function negatives(input, empty) {
  const [other, first] = input.packets
  const cases = {}
  const alter = (name, packet) => { cases[name] = { ...input, packets: [packet, other] } }
  const edit = (name, fn) => alter(name, signed(fn(first.body)))
  const replace = (name, from, to) => edit(name, body => {
    assert(body.includes(from), name)
    return body.replace(from, to)
  })
  replace('future capture', '"captured":999', '"captured":1001')
  replace('expired row', '"at":940', '"at":939')
  replace('row after capture', '"at":999', '"at":1000')
  replace('duplicate id', '"core"', '"ui"')
  replace('foreign id', '"core"', '"unexpected"')
  replace('negative value', '"value":0', '"value":-1')
  replace('non-integral', '"value":0', '"value":1.5')
  replace('boolean', '"value":0', '"value":true')
  replace('exponent', '"value":0', '"value":0e0')
  replace('out of range', '"value":100', '"value":101')
  replace('null', '"value":0', '"value":null')
  replace('unknown field', '"at":940', '"at":940,"extra":1')
  replace('duplicate key', '"at":940', '"at":998,"at":940')
  replace('duplicate extension', '"b":', '"b":"x","b":')
  replace('noncanonical order', '"10":"ten","2":"two"', '"2":"two","10":"ten"')
  replace('whitespace', '"rows":', '"rows": ')
  replace('required feature', '"requires":[]', '"requires":["later"]')
  replace('incomplete status', '"complete"', '"partial"')
  replace('index', '"index":0', '"index":-1')
  replace('new major', '[0,2]', '[1,2]')
  replace('downgrade', '[0,2]', '[0,1]')
  alter('wrong signer', signed(first.body, 1))
  alter('tampering', { ...first, body: first.body.replace('100}', '99}') })
  alter('base64', { ...first, signature: first.signature + '\n' })
  replace('missing row', ',{"id":"core","at":940,"value":0}', '')
  replace('extension name', '"vendor"', '"bad name"')
  replace('extension type', '"optional"', 'false')
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
  alter('nonzero pad bits', { ...first, signature: first.signature.replace(/.==$/, end =>
    alphabet[alphabet.indexOf(end[0]) + 1] + '==') })
  alter('extra', { ...first, metadata: 'unexpected' })
  alter('oversized', signed(sized(first.body, 1048577)))
  cases.permission = { ...input, policy: { ...policy, trust: policy.trust.map(g => ({ ...g, modes: ['observe'] })) } }
  const split = shared(input)
  cases.mixedTimes = { ...split, packets: [signed(split.packets[0].body.replace('"captured":999', '"captured":1000')), split.packets[1]] }
  const future = { ...input.plan, minor: 3 }
  cases.unsupported = { ...input, plan: future, policy: { ...policy, minor: 3 },
    packets: input.packets.map((p, i) => signed(p.body.replace(intent(input.plan), intent(future)).replace('[0,2]', '[0,3]'), 1 - i)) }
  cases.expiredEmpty = { ...empty, policy: { ...policy, now: 1061 } }
  cases.partial = { ...input, packets: [first] }
  cases.duplicate = { ...input, packets: [first, first] }
  cases.revoked = { ...input, policy: { ...policy, trust: policy.trust.slice(1) } }
  cases.olderReader = { ...input, policy: { ...policy, minor: 1 } }
  for (const [field, value] of Object.entries({ generation: 2, subject: 'other', delivery: 'foreign',
    task: '0'.repeat(64), mode: 'upsert' })) {
    cases[field] = { ...input, plan: { ...input.plan, [field]: value } }
  }
  for (const i of v.scope.keys()) {
    const trust = policy.trust.map(g => ({ ...g, scope: g.scope.with(i, 'different') }))
    cases['address-' + i] = { ...input, policy: { ...policy, trust } }
  }
  return cases
}

// Test the byte ceiling with otherwise valid extensions at the boundary.
function sized(body, size) {
  const base = JSON.parse(body)
  const extensions = {}
  const available = size - Buffer.byteLength(canonical({ ...base, extensions })) + 1
  const count = Math.ceil(available / 170)
  let remaining = available - count * 10
  for (let i = count; i > 0; i--) {
    const length = Math.ceil(remaining / i)
    extensions[String(1000 + i)] = 'x'.repeat(length)
    remaining -= length
  }
  const result = canonical({ ...base, extensions })
  assert.equal(Buffer.byteLength(result), size)
  return result
}

function shared(input) {
  const parts = input.plan.parts.map(p => ({ ...input.plan.parts[0], ids: p.ids }))
  const plan = { ...input.plan, parts }
  return { ...input, plan, packets: input.packets.map(p => signed(p.body.replace(intent(input.plan), intent(plan)))) }
}

function controls(input) {
  const [other, first] = input.packets
  const rotating = { ...policy.trust[0], key: policy.trust[1].key }
  return [shared(input), { ...input, packets: input.packets.toReversed() },
    { ...input, packets: [other, signed(sized(first.body, 1048576))] },
    { ...input, policy: { ...policy, trust: [rotating, ...policy.trust] } },
    { ...input, packets: [signed(other.body.replace('"captured":999', '"captured":1000'), 1), first] }]
}

function verifyReference({ plan, packets, policy }) {
  const trust = policy.trust.map(g => ({ ...g, key: createPublicKey({
    key: Buffer.from(g.key, 'base64'), type: 'spki', format: 'der',
  }) }))
  const decoded = packets.map(p => {
    assert.deepEqual(Object.keys(p).sort(), ['body', 'signature'])
    const signature = Buffer.from(p.signature, 'base64')
    assert(signature.toString('base64') === p.signature)
    return { body: p.body, signature }
  })
  verifyBatch(plan, decoded, { ...policy, trust })
}

function expectedBodies({ packets }) {
  return packets.map(p => p.body).sort((a, b) => JSON.parse(a).index - JSON.parse(b).index)
}

export function conformance(extra = {}) {
  execFileSync('cargo', ['build', '--locked', '--quiet', '--manifest-path', 'implementations/rust/Cargo.toml',
    '--target-dir', target], { cwd })
  execFileSync('go', ['build', '-o', target + '/trial-go', 'implementations/go/main.go'], { cwd })
  const readers = {
    rust: [target + '/debug/evidence-trial'], go: [target + '/trial-go'],
    python: ['python3', '-B', 'implementations/python.py'], typescript: [process.execPath, 'implementations/typescript.mts'],
  }
  const writers = { ...readers, shell: ['bash', 'implementations/produce.sh'] }
  if (extra.reader) readers.candidate = extra.reader
  if (extra.writer) writers.candidate = extra.writer
  const batches = v.minors.flatMap(minor => v.modes.map(mode => requests(minor, mode)))
  batches.push(requests(2, 'snapshot', true))
  const valid = {}
  for (const [writer, command] of Object.entries(writers)) {
    const published = produce(command, batches)
    published.forEach(verifyReference)
    valid[writer] = published
  }
  const invalid = negatives(valid.rust[10], valid.rust.at(-1))
  for (const [name, trial] of Object.entries(invalid)) assert.throws(() => verifyReference(trial), name)
  invalid.duplicateEnvelope = JSON.stringify(valid.rust[10]).replace('"body":', '"body":"invalid","body":')
  const framed = JSON.stringify(valid.rust[10])
  invalid.duplicatePackets = framed.replace('"packets":', '"packets":[],"packets":')
  invalid.extraField = framed.replace('"op":', '"unknown":true,"op":')
  invalid.wrongCase = framed.replace('"packets":', '"Packets":')
  const probes = controls(valid.rust[10])
  probes.forEach(verifyReference)
  const matrix = []
  const failures = []
  for (const [reader, command] of Object.entries(readers)) {
    const good = Object.values(valid).flat()
    const answers = run(command, [...good, ...Object.values(invalid), ...probes, good[0]])
    for (const [writer, inputs] of Object.entries(valid)) {
      for (const { packets, plan } of inputs) {
        const expected = { ok: true, bodies: expectedBodies({ packets }) }
        assert.deepEqual(answers.shift(), expected, [writer, reader, plan.mode, plan.minor].join('/'))
      }
      matrix.push({ writer, reader, batches: inputs.length })
    }
    for (const label of Object.keys(invalid)) {
      if (JSON.stringify(answers.shift()) !== '{"ok":false}') failures.push([reader, label])
    }
    for (const probe of [...probes, good[0]]) {
      assert.deepEqual(answers.shift(), { ok: true, bodies: expectedBodies(probe) },
        reader + ' must accept valid controls after rejection')
    }
  }
  assert.deepEqual(failures, [], 'incorrectly accepted inputs')
  return { minors: v.minors, matrix, rejectionsPerReader: Object.keys(invalid).length }
}

if (import.meta.main) {
  const [, , role, ...command] = process.argv
  if (role) assert(['reader', 'writer'].includes(role) && command.length, 'expected reader|writer COMMAND [ARGS...]')
  console.log(JSON.stringify(conformance(role ? { [role]: command } : {})))
}
