// Each codec receives only the written profile. Expected bytes and rejection
// cases are generated independently of both readers.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempDisposableSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { Journal } from '../alternatives/observation.mjs'
import { decision } from './shadow.mjs'

const here = import.meta.dirname
const write = (value, max = 2) => ({ op: 'write', max, value })
const read = (packet, max = 2) => ({ op: 'read', max, packet })
const invalid = { error: 'invalid' }

function exchange(command, requests) {
  const [exe, ...args] = command
  const result = execFileSync(exe, args, {
    cwd: here, encoding: 'utf8', timeout: 15000, input: requests.map(r => JSON.stringify(r)).join('\n') + '\n',
  })
  const replies = result.trim().split('\n').map(line => JSON.parse(line))
  assert.equal(replies.length, requests.length)
  return replies
}

function sample(version, kind, facts, id) {
  return { version, source: 'ci', id, subject: 'crate:sample', revision: 'a'.repeat(40),
    observed: 1780000000, task: 'b'.repeat(64), native: 'c'.repeat(64), procedure: 'd'.repeat(64), kind, facts }
}

const fixtures = [
  sample(1, 'coverage', { hit: 76, total: 100 }, 'run-1'),
  sample(1, 'findings', { count: 0 }, 'run-2'),
  sample(2, 'coverage', { hit: 0, total: 1e9, files: 4, unit: 'line' }, 'run-3'),
  sample(2, 'findings', { count: 0, scanned: 4, complete: false }, 'run-4'),
  sample(2, 'findings', { count: 0, scanned: 4, complete: true }, 'run-5'),
  sample(2, 'findings', { count: 1, scanned: 4, complete: true }, 'run-6'),
]

function adversarial() {
  const [a, b, c, d] = fixtures
  const malformed = [
    ...Object.keys(a).map(key => ({ ...a, [key]: undefined })),
    ...[{ source: 'wrong scope' }, { source: 'a\n' }, { subject: 'é' }, { revision: 'a'.repeat(41) },
      { observed: 0 }, { observed: 4102444801 }, { task: true }, { native: 'C'.repeat(64) },
      { procedure: 'short' }, { version: 3 }, { version: true }, { delete: true },
      { kind: 'unknown' }, { id: 'a'.repeat(129) }, { facts: c.facts }].map(patch => ({ ...a, ...patch })),
    ...[{ hit: 101 }, { total: 0 }, { hit: false }, { total: 1e9 + 1 }, { hit: -1 },
      { files: 1 }].map(change => ({ ...a, facts: { ...a.facts, ...change } })),
    { ...b, facts: { count: null } }, { ...d, facts: { ...d.facts, complete: 1 } },
    { ...d, facts: { ...d.facts, scanned: 0 } }, { ...c, facts: { ...c.facts, unit: 'branch' } },
    { ...c, facts: { ...c.facts, files: 0 } }, { ...c, facts: a.facts },
  ]
  const text = JSON.stringify(a)
  return [
    ...malformed.flatMap(value => [write(value), read(JSON.stringify(value))]),
    ...[text + ' ', text.slice(1), '{"id":"duplicate",' + text.slice(1),
      text.replace('"hit":76', '"hit":76,"hit":76'), text.replace('76,', '76.0,'),
      text.replace('ci', '\\u0063i'), 'x'.repeat(2049)].map(packet => read(packet)),
    write(c, 1), read(JSON.stringify(d), 1), read(text, 3), write(a, false), { ...write(a), mode: 'delete' },
  ]
}

// Exercise the same immutable event model with decoded values. An upgraded
// record is a conflict if it tries to reuse the original event identity.
function observe(journal, value) {
  const { source, id, subject, observed, native, kind, version, ...facts } = value
  const meta = { source: 'urn:lab:' + source, id, subject, time: new Date(observed * 1000).toISOString(),
    digest: native, type: 'lab.' + kind + '.v' + version, mediaType: 'application/octet-stream' }
  return journal.observe({ meta, facts })
}

export function conformance(real = []) {
  const dir = mkdtempDisposableSync(join(tmpdir(), 'typed-'))
  try {
    const go = join(dir.path, 'codec')
    execFileSync('go', ['build', '-o', go, 'client.go'], { cwd: here, timeout: 90000 })
    const clients = { go: [go], python: ['python3', '-B', 'client.py'] }
    const values = [...fixtures, ...real]
    const bad = adversarial()
    const pairs = []
    let packets
    for (const [writer, command] of Object.entries(clients)) {
      const output = exchange(command, values.map(value =>
        write(Object.fromEntries(Object.entries(value).reverse()), value.version)))
      const batch = output.map(({ packet }) => packet)
      assert.deepEqual(batch, values.map(v => JSON.stringify(v)))
      if (writer === 'go') packets = batch.slice(fixtures.length)
      for (const [reader, receive] of Object.entries(clients)) {
        // New readers can read old bytes. Old readers must resume after a
        // rejected upgrade and must never interpret missing fields as zero.
        const responses = exchange(receive, batch.map(p => read(p)))
        assert.deepEqual(responses, values.map(value => ({ value })))
        const findings = responses.filter(r => r.value.kind === 'findings').map(r => decision(r.value))
        assert.deepEqual(findings, ['unknown', 'unknown', 'pass', 'fail'])
        const old = exchange(receive, [read(batch[0], 1), read(batch[2], 1), read(batch[1], 1)])
        assert.deepEqual(old, [responses[0], invalid, responses[1]])
        const history = new Journal()
        assert.equal(observe(history, responses[0].value), 'accepted')
        assert.equal(observe(history, old[0].value), 'retry')
        const upgraded = { ...responses[2].value, id: responses[0].value.id }
        assert.throws(() => observe(history, upgraded), /conflict/)
        assert.equal(observe(history, responses[2].value), 'accepted')
        pairs.push({ writer, reader, exchanged: batch.length })
      }
      assert.deepEqual(exchange(command, [...bad, read(batch[0])]),
        [...bad.map(() => invalid), { value: fixtures[0] }])
    }
    return { packets, pairs, rejections: bad.length }
  } finally {
    dir.remove()
  }
}

if (import.meta.main) console.log(JSON.stringify(conformance()))
