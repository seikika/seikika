import assert from 'node:assert/strict'
import test from 'node:test'
import { apply } from './admission.mjs'
import { check } from './model.mjs'

test('the state graph covers both acceptance and rejection, including older observations', () => {
  const report = check({ sequences: 0, ledgerSequences: 0 })
  assert(report.states >= 36)
  assert.equal(report.transitions, report.states * 15)
  assert(report.rejected > 0 && report.accepted > 0)
  assert.equal(report.accepted + report.rejected, report.transitions)
})

test('replay a deterministic sample through signatures and SQLite admission', () => {
  const options = { seed: 7, sequences: 20, ledgerSequences: 3 }
  const first = check(options)
  assert.deepEqual(check(options), first)
  assert.notEqual(first.traceHash, check({ ...options, seed: 8 }).traceHash)
  assert.equal(first.ledgerTransitions, first.ledgerSequences * first.depth)
  assert.equal(first.steps, first.depth * first.sequences)
})

test('a reducer accepting unapproved drops produces a replayable counterexample', () => {
  function unchecked(state, plan, parts) {
    apply(state, plan, parts, true)
  }
  assert.throws(() => check({ sequences: 0 }, unchecked), /trace: extraApproval/)
})

test('an omitted ID loses its old timestamp when a checkpoint replaces the inventory', () => {
  const state = { view: new Map(), times: new Map(), captured: 0 }
  const plan = { task: 't', subject: 's', mode: 'upsert', drops: [] }
  const old = [{ captured: 100, rows: [{ id: 'a', at: 99, value: 100 }] }]
  apply(state, plan, old)
  apply(state, { ...plan, mode: 'snapshot', drops: ['a'] }, [{ captured: 100, rows: [] }])
  assert.throws(() => apply(state, plan, old), /older measurement/)
})
