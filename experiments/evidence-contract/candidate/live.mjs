// Compare the actual Pages verdicts with the CI replay. The caller checks
// run identity. These six observations have no authority over either report.
import { readFileSync, writeFileSync } from 'node:fs'

// Keep the expected inventory independent of what either producer returned.
export const crateIds = Object.freeze(
  ['connect-core', 'derive', 'expr', 'model', 'org', 'secrets'].map(s => 'crate:seikika-' + s),
)

function check(condition, reason) {
  // Assertions on whole inputs can print repository paths and raw evidence.
  if (!condition) throw new Error('Pages coverage comparison failed: ' + reason)
}

function exact(value, names) {
  return value && Object.getPrototypeOf(value) === Object.prototype &&
    Object.keys(value).length === names.length && names.every(name => Object.hasOwn(value, name))
}

function count(n) {
  return Number.isSafeInteger(n) && n >= 0 && !Object.is(n, -0)
}

function index(rows, fields) {
  check(Array.isArray(rows) && rows.length === crateIds.length, 'incomplete roster')
  const result = new Map()
  for (const row of rows) {
    check(exact(row, fields), 'row shape')
    check(crateIds.includes(row.id) && !result.has(row.id), 'unexpected or duplicate crate')
    check(count(row.linePercent) && row.linePercent <= 100 && count(row.uncoveredLineCount), 'invalid counts')
    check(row.uncoveredLineCount > 0 || row.linePercent === 100, 'inconsistent counts')
    result.set(row.id, row)
  }
  return result
}

const factFields = ['id', 'linePercent', 'uncoveredLineCount']

// Mirror only the two rules in .seikika/standards/coverage.yaml. A rounded
// percentage alone cannot establish that every counted line ran.
function validateLive(rows) {
  const live = index(rows, [...factFields, 'reported', 'linesCovered', 'level'])
  for (const actual of live.values()) {
    const all = actual.uncoveredLineCount === 0
    check(actual.reported === 'pass' && actual.linesCovered === (all ? 'pass' : 'fail'), 'changed rule')
    check(actual.level === (all ? 'silver' : 'bronze'), 'changed score')
  }
  return live
}

export function compareLive(rows, facts) {
  const live = validateLive(rows)
  const replay = index(facts, factFields)
  let silver = 0
  for (const [id, actual] of live) {
    const { linePercent, uncoveredLineCount } = replay.get(id)
    check(linePercent === actual.linePercent && uncoveredLineCount === actual.uncoveredLineCount, 'changed facts')
    if (uncoveredLineCount === 0) silver++
  }
  return { records: live.size, reported: live.size, bronze: live.size - silver, silver }
}

export function liveRows(report) {
  const scores = report?.scores?.['maintainer-rust-coverage']
  check(report?.portalName === 'seikika' && scores && report.entities, 'expected self-portal')
  const active = Object.keys(scores).filter(id => scores[id]?.level !== 'skipped')
  check(active.length === crateIds.length && crateIds.every(id => active.includes(id)), 'measured roster')
  const measured = Object.values(report.entities).filter(e => e?.provenance?.tool === 'connector:rust-coverage')
  check(measured.length === crateIds.length, 'coverage roster')
  const rows = crateIds.map(id => {
    const { fields, provenance } = report.entities[id] ?? {}
    check(fields?.tool === 'llvm-cov', 'tool')
    check(['tool', 'linePercent', 'uncoveredLineCount'].every(
      key => provenance?.[key] === 'connector:rust-coverage'), 'source')
    const { linePercent, uncoveredLineCount } = fields
    const { rules, level, measures } = scores[id] ?? {}
    check(exact(rules, ['reported', 'lines-covered']), 'rule inventory')
    if (uncoveredLineCount > 0 || measures?.['lines-covered'] !== undefined) {
      check(measures?.['lines-covered'] === uncoveredLineCount, 'changed failure measure')
    }
    return { id, linePercent, uncoveredLineCount, reported: rules.reported, linesCovered: rules['lines-covered'], level }
  })
  // Validate types and policy before exporting any data across workflows.
  validateLive(rows)
  return rows
}

if (import.meta.main) {
  try {
    const [input, output] = process.argv.slice(2)
    const rows = liveRows(JSON.parse(readFileSync(input, 'utf8')))
    writeFileSync(output, JSON.stringify(rows) + '\n', { flag: 'wx', mode: 0o600 })
  } catch {
    console.error('Unable to export the six measured Pages coverage results')
    process.exitCode = 1
  }
}
