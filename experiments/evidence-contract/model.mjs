// Finite abstraction of one stream: two row IDs, two tasks, two times and two values.
// Exhaust the reachable graph, then exercise longer paths in randomized order.
import assert from 'node:assert/strict'
import { createHash, generateKeyPairSync, sign } from 'node:crypto'
import { Ledger, apply } from './admission.mjs'
import { digest, intent } from './wire.mjs'

const task = digest('task')
const other = digest('different')
const scope = ['tenant', 'portal', 'child', 'adapter', 'source', 'kind']
const actions = [
  'full', 'replace', 'empty', 'incomplete', 'drop', 'unauthorizedDrop', 'extraApproval',
  'fail', 'pass', 'add', 'observe', 'switch', 'differentTask', 'delayed', 'older',
]

// Declarative expected outcomes. Undefined means rejection. A missing value is
// different from a failing score. A barrier says a@99 would be stale, even after
// deletion. Early means the latest active capture was at 99, so another is legal.
function predict(s, action) {
  const base = { task, barrier: true }
  const delta = s.task === other ? undefined : { ...s, task, early: false }
  switch (action) {
    case 'full': return { ...base, a: 0, b: 100 }
    case 'replace': return { ...base, a: 100 }
    case 'empty': return base
    case 'incomplete': return s.b === undefined ? { ...base, a: 100 } : undefined
    case 'drop': return delta && s.a !== undefined ? { ...delta, barrier: true, a: undefined } : undefined
    case 'unauthorizedDrop':
    case 'extraApproval': return undefined
    case 'fail': return delta && { ...delta, barrier: true, a: 0 }
    case 'pass': return delta && { ...delta, barrier: true, a: 100 }
    case 'add': return delta && { ...delta, b: 100 }
    case 'observe': return s
    case 'switch': return { task: other, a: 100, barrier: true }
    case 'differentTask': return s.task === task ? undefined : { ...s, task: other, b: 100 }
    case 'delayed': return s.barrier ? undefined : delta && { ...delta, a: 100 }
    case 'older': return s.task && !s.early ? undefined : { task, a: 100, early: true }
  }
}

// Independent event encoding for the reducer and the signed end-to-end checks.
function publication(s, action, generation) {
  const all = ['a', 'b'].filter(id => s[id] !== undefined)
  const missing = all.filter(id => id !== 'a')
  const [mode, values, drops = []] = {
    full: ['snapshot', { a: 0, b: 100 }],
    replace: ['snapshot', { a: 100 }, missing],
    empty: ['snapshot', {}, all],
    incomplete: ['snapshot', { a: 100 }],
    drop: ['delete', { a: null }, ['a']],
    unauthorizedDrop: ['delete', { a: null }],
    extraApproval: ['snapshot', { a: 100 }, [...missing, 'a']],
    fail: ['upsert', { a: 0 }],
    pass: ['upsert', { a: 100 }],
    add: ['upsert', { b: 100 }],
    observe: ['observe', { a: 100 }],
    switch: ['snapshot', { a: 100 }, missing],
    differentTask: ['upsert', { b: 100 }],
    delayed: ['upsert', { a: 100 }],
    older: ['upsert', { a: 100 }],
  }[action]
  const captured = action === 'older' ? 99 : 100
  const at = action === 'delayed' ? 99 : captured
  const rows = Object.entries(values).map(([id, value]) => ({ id, at, value }))
  const plan = {
    minor: 0, scope, subject: 'source', delivery: 'd' + generation, generation, mode, drops,
    task: action === 'differentTask' || action === 'switch' ? other : task,
    parts: [{ producer: 'worker', measurement: 'm' + generation, ids: Object.keys(values) }],
  }
  return { plan, part: { rows, captured } }
}

function projection() {
  return { view: new Map(), times: new Map(), captured: 0 }
}

function visible(state) {
  return Object.fromEntries(['a', 'b'].filter(id => state[id] !== undefined).map(id => [id, state[id]]))
}

function advance(current, event, wanted, reduce) {
  const next = { ...current, view: new Map(current.view), times: new Map(current.times) }
  try {
    reduce(next, event.plan, [event.part])
  } catch (error) {
    if (wanted || !(error instanceof assert.AssertionError)) throw error
    return current
  }
  if (!wanted) throw Error('unexpected acceptance')
  const size = Number(wanted.a !== undefined) + Number(wanted.b !== undefined)
  if (next.view.size !== size || next.view.get('a') !== wanted.a || next.view.get('b') !== wanted.b) {
    throw Error('unexpected projection')
  }
  return next
}

// Include both states in the search key. A hidden divergence in implementation
// metadata can become observable in a later step.
function graph(reduce) {
  const queue = [{ expected: {}, actual: projection(), trace: [] }]
  const seen = new Set()
  let accepted = 0, rejected = 0
  for (const { expected, actual, trace } of queue) {
    const key = JSON.stringify([expected.a, expected.b, expected.task, expected.barrier, expected.early,
      actual.captured, actual.lineage, actual.inventory, [...actual.times], [...actual.view]])
    if (seen.has(key)) continue
    // Guard against an accidental change that makes the abstraction unbounded.
    assert(seen.size < 10_000)
    seen.add(key)
    for (const action of actions) {
      const wanted = predict(expected, action)
      const event = publication(expected, action, trace.length + 1)
      const path = [...trace, action]
      try {
        const next = advance(actual, event, wanted, reduce)
        if (wanted) {
          accepted++
          queue.push({ expected: wanted, actual: next, trace: path })
        } else rejected++
      } catch (error) {
        throw Error('trace: ' + path.join(' → '), { cause: error })
      }
    }
  }
  return { states: seen.size, transitions: accepted + rejected, accepted, rejected }
}

function signedTrial() {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519')
  const trust = [{ key: publicKey, producer: 'worker', scope, modes: ['snapshot', 'upsert', 'delete', 'observe'] }]
  const db = new Ledger(':memory:', { now: 100, maxAge: 2, trust })
  return {
    close() { db.close() },
    replay({ plan, part }, wanted, expected, count) {
      const body = JSON.stringify({
        version: [0, 0], requires: [], intent: intent(plan), index: 0,
        status: 'complete', captured: part.captured, rows: part.rows, extensions: {},
      })
      const packets = [{ body, signature: sign(null, Buffer.from(body), privateKey) }]
      if (wanted) {
        assert.throws(() => db.accept(plan, packets, () => { throw Error('interrupt') }), /interrupt/)
        assert.equal(db.samples(scope), count)
        assert.deepEqual(db.view(scope), visible(expected))
        assert.equal(db.accept(plan, packets), 'accepted')
        assert.equal(db.accept(plan, packets), 'retry')
        db.policy.trust = []
        assert.throws(() => db.accept(plan, packets), /unauthorized/)
        if (wanted.task) assert.throws(() => db.view(scope), /unauthorized/)
        db.policy.trust = trust
      } else {
        assert.throws(() => db.accept(plan, packets), assert.AssertionError)
      }
      assert.deepEqual(db.view(scope), visible(wanted ?? expected))
      assert.equal(db.samples(scope), count + Number(Boolean(wanted)))
      assert.equal(db.history(scope).length, db.samples(scope))
    },
  }
}

export function check({
  seed = 708, depth = 12, sequences = 100_000, ledgerSequences = Math.min(sequences, 32),
} = {}, reduce = apply) {
  assert(Number.isInteger(seed) && seed >= 0 && seed < 2 ** 32)
  assert(Number.isInteger(depth) && depth > 0 && depth <= 32)
  assert(Number.isSafeInteger(sequences) && sequences >= 0)
  assert(Number.isInteger(ledgerSequences) && ledgerSequences >= 0 && ledgerSequences <= sequences)
  const bounded = graph(reduce)
  const hash = createHash('sha256')
  let random = seed
  for (let i = 0; i < sequences; i++) {
    const trial = i < ledgerSequences ? signedTrial() : null
    const trace = []
    let expected = {}, actual = projection(), count = 0
    try {
      for (let j = 0; j < depth; j++) {
        random = (Math.imul(random, 1664525) + 1013904223) >>> 0
        const index = Math.floor(random * actions.length / 2 ** 32)
        trace.push(index)
        const wanted = predict(expected, actions[index])
        const event = publication(expected, actions[index], count + 1)
        actual = advance(actual, event, wanted, reduce)
        trial?.replay(event, wanted, expected, count)
        if (wanted) {
          count++
          expected = wanted
        }
      }
      hash.update(Buffer.from(trace))
    } catch (error) {
      throw Error(`seed ${seed} sequence ${i} trace: ${trace.map(k => actions[k]).join(' → ')}`, { cause: error })
    } finally {
      trial?.close()
    }
  }
  return { ...bounded, seed, depth, sequences, steps: depth * sequences, ledgerSequences,
    ledgerTransitions: depth * ledgerSequences, traceHash: hash.digest('hex') }
}

if (import.meta.main) console.log(JSON.stringify(check()))
