// Change the interpretation of a retained source without changing its history.
// The controller holds the original export even for packets that omit it.
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import { Journal, digest } from './observation.mjs'

const v1 = 'org.example.derived.v1'
const v2 = 'org.example.derived.v2'

function derivation(parent, type, facts) {
  const native = Buffer.from(JSON.stringify({ parent, ...facts }))
  const meta = { ...parent, type, id: type, mediaType: 'application/json', digest: digest(native) }
  return { native, meta, facts: JSON.parse(native) }
}

function decide({ meta, facts }, available, supported) {
  if (!supported.includes(meta.type)) return 'unknown'
  const source = available.find(item => isDeepStrictEqual(item.meta, facts.parent))
  if (!source || source.meta.subject !== meta.subject) return 'unknown'
  if (meta.type === v1) return facts.percent >= 80 ? 'pass' : 'fail'
  if (meta.type === v2 && facts.total > 0) return facts.hit * 100 >= 80 * facts.total ? 'pass' : 'fail'
  return 'unknown'
}

export function replayCorrection(codec, keys, { input, project }) {
  const journal = new Journal()
  const executions = []
  function append(record, parser) {
    const bundle = codec.encode(record, keys)
    const { meta, facts } = codec.decode(bundle, { publicKey: keys.publicKey }, parser)
    journal.observe({ meta, facts })
    if (meta.type === input.meta.type) executions.push({ meta, facts })
    return { meta, facts }
  }
  const source = append(input, project)
  // A legacy parser wrongly assumed every file was fully covered.
  const original = append(derivation(source.meta, v1, { percent: 100 }), JSON.parse)
  const [, total, hit] = /LF:(\d+)\nLH:(\d+)/.exec(input.native.toString())
  const revised = append(derivation(source.meta, v2, { hit: +hit, total: +total }), JSON.parse)
  assert.equal(journal.size, 3)
  const both = [v1, v2]
  const withdrawn = executions.filter(item => item.meta.id !== source.meta.id)
  assert.equal(decide(original, withdrawn, both), 'unknown')
  return {
    executions: executions.length,
    original: decide(original, executions, both),
    revised: decide(revised, executions, both),
    oldReader: decide(revised, executions, [v1]),
    afterWithdrawal: decide(revised, withdrawn, both),
  }
}
