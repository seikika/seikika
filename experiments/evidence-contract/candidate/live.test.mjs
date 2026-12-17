import assert from 'node:assert/strict'
import test from 'node:test'
import { compareLive, crateIds, liveRows } from './live.mjs'

const card = 'maintainer-rust-coverage'
const ids = ['connect-core', 'derive', 'expr', 'model', 'org', 'secrets'].map(s => 'crate:seikika-' + s)
// One uncovered line can still round to 100%. The rule uses the count.
const facts = ids.map((id, i) => ({ id, linePercent: 100, uncoveredLineCount: i }))

function report() {
  const entities = {}
  const scores = { 'crate:unmeasured': { level: 'skipped' } }
  for (const { id, linePercent, uncoveredLineCount } of facts) {
    const connector = 'connector:rust-coverage'
    entities[id] = {
      fields: { tool: 'llvm-cov', linePercent, uncoveredLineCount, uncoveredLines: ['private/path.rs:7'] },
      provenance: { tool: connector, linePercent: connector, uncoveredLineCount: connector },
    }
    scores[id] = {
      level: uncoveredLineCount ? 'bronze' : 'silver',
      rules: { reported: 'pass', 'lines-covered': uncoveredLineCount ? 'fail' : 'pass' },
      evidence: { reported: ['private result'] },
    }
    if (uncoveredLineCount) scores[id].measures = { 'lines-covered': uncoveredLineCount }
  }
  return { portalName: 'seikika', entities, scores: { [card]: scores } }
}

test('only the six coverage results leave the Pages report, including a rounded false pass', () => {
  const rows = liveRows(report())
  assert.deepEqual(crateIds, ids)
  assert.deepEqual(rows, facts.map((f, i) => ({
    ...f, reported: 'pass', linesCovered: i ? 'fail' : 'pass', level: i ? 'bronze' : 'silver',
  })))
  assert.deepEqual(compareLive(rows, facts.toReversed()), { records: 6, reported: 6, bronze: 5, silver: 1 })
})

test('missing, unknown and incorrect live decisions block a match', () => {
  const id = ids[1]
  for (const alter of [
    r => { r.portalName = 'other' },
    r => { delete r.entities[id] },
    r => { r.entities[id].fields.tool = 'other' },
    r => { delete r.entities[id].provenance.tool },
    r => { r.entities[id].provenance.linePercent = 'connector:other' },
    r => { r.entities['crate:unmeasured'] = r.entities[id] },
    r => { r.scores[card][ids[0]].measures = { 'lines-covered': 2 } },
    r => { r.scores[card][id].level = 'skipped' },
    r => { r.scores[card][id].level = 'silver' },
    r => { r.scores[card][id].measures['lines-covered'] = 2 },
    r => { r.scores[card][id].rules.reported = 'unknown' },
    r => { r.scores[card][id].rules['lines-covered'] = 'pass' },
    r => { r.scores[card][id].rules.new = 'pass' },
    r => { r.scores[card]['crate:extra'] = r.scores[card][id] },
  ]) {
    const r = report()
    alter(r)
    assert.throws(() => liveRows(r), /Pages/)
  }
})

test('neither matching totals nor matching verdicts can hide different observations', () => {
  const rows = liveRows(report())
  const changed = (array, patch) => array.with(1, { ...array[1], ...patch })
  assert.throws(() => compareLive(rows, changed(facts, { uncoveredLineCount: 2 })))
  assert.throws(() => compareLive(rows, changed(facts, { linePercent: 99 })))
  assert.throws(() => compareLive(changed(rows, { linesCovered: 'pass' }), facts))
  for (const bad of [rows.slice(1), [...rows, rows[0]], rows.with(1, rows[0]),
    changed(rows, { id: 'private-crate' }), changed(rows, { hidden: 'private-field' })]) {
    assert.throws(() => compareLive(bad, facts), error => !error.message.includes('private'))
  }
  for (const patch of [
    { linePercent: '100' }, { linePercent: 101 }, { linePercent: -1 }, { linePercent: 99.5 },
    { uncoveredLineCount: -1 }, { uncoveredLineCount: 2 ** 53 }, { uncoveredLineCount: true },
  ]) {
    assert.throws(() => compareLive(changed(rows, patch), changed(facts, patch)))
  }
})
