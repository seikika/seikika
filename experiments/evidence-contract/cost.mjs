// Read trusted local job logs. No network, account or credentials required.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { crateIds } from './candidate/live.mjs'
import { cli } from './economics.mjs'

const timer = /seikika: still running connectors? [^;]*\brust-coverage\b[^;]* after (\d+) s;/

// Earlier jobs had no capture events. Each watchdog restarted at 15 seconds.
// Buffered stderr can assign several notices nearly the same UTC log time.
export function history(lines) {
  const delays = []
  for (const line of lines) {
    const match = timer.exec(line)
    if (!match) continue
    const delay = Number(match[1])
    if (delay === 15) delays.push(delay)
    else {
      assert.equal(delay, delays.at(-1) + 60, 'incomplete watchdog sequence')
      delays[delays.length - 1] = delay
    }
  }
  assert.ok(delays.length, 'missing Rust coverage notices')
  return delays
}

// All five receipts belong to the same self-portal job, but the assessment
// command can omit sources outside its rubric. Only Rust emits per-crate starts.
export function current(lines) {
  const collectors = ['rust-coverage', 'maintainer-python', 'maintainer-shell', 'py-coverage', 'js-coverage']
  const events = []
  const crates = []
  const skipped = new Set()
  for (const line of lines) {
    assert.ok(!timer.test(line), 'unexpected live coverage notice')
    const raw = line.replace(/^\d{4}-\d\d-\d\dT\S+Z /, '')
    const omission = /^seikika assess check: not running (.*) \(/.exec(raw)
    if (omission) omission[1].split(', ').forEach(name => skipped.add(name))
    if (!raw.startsWith('{') || !raw.includes('"connector"') || !raw.includes('"event"')) continue
    const row = JSON.parse(raw)
    if (!collectors.includes(row.connector)) continue
    if (row.event === 'execution' && row.connector === 'rust-coverage') {
      assert.ok(!events.some(e => e.connector === row.connector) && row.exit === 0, 'failed or late execution')
      crates.push('crate:' + row.crate)
    } else events.push(row)
  }
  assert.deepEqual(crates.sort(), crateIds)
  const summary = {}
  for (const name of collectors) {
    const [capture, ...reads] = events.filter(row => row.connector === name)
    assert.equal(capture?.event, 'capture', 'missing capture for ' + name)
    assert.match(capture.sha256, /^[0-9a-f]{64}$/)
    assert.ok(Number.isSafeInteger(capture.elapsedMs) && capture.elapsedMs >= 0)
    assert.ok(Number.isSafeInteger(capture.bytes) && capture.bytes > 0)
    assert.ok(Number.isSafeInteger(capture.records) && capture.records > 0)
    if (name === 'rust-coverage') assert.equal(capture.records, crates.length)
    assert.equal(reads.length, skipped.has(name) ? 3 : 4, 'unexpected receipt count for ' + name)
    for (const row of reads) {
      assert.ok(row.event === 'acquisition' && row.outcome === 'reused', 'missing reuse for ' + name)
      assert.ok(row.attempt && reads[0].attempt === row.attempt && row.sha256 === capture.sha256, 'changed receipt')
      assert.equal(row.records, capture.records)
    }
    summary[name] = { reads: reads.length, elapsedMs: capture.elapsedMs, bytes: capture.bytes }
  }
  return { rustExecutions: crates.length, summary }
}

export function sql() {
  let baseline
  return ['live', 'prefer-existing', 'observe-only', 'offline', 'retry'].map(mode => {
    const raw = execFileSync('python3', ['-B', join(import.meta.dirname, 'cost.py'), mode], {
      env: { PATH: dirname(cli) + ':' + process.env.PATH },
      stdio: ['ignore', 'pipe', 'pipe'], timeout: 60000,
    })
    const { scores, ...metrics } = JSON.parse(raw)
    assert.equal(scores.length, mode === 'retry' ? 1 : 5)
    baseline ??= scores[0]
    for (const score of scores) assert.deepEqual(score, baseline)
    assert.equal(metrics.copiedBytes, metrics.exportBytes)
    return metrics
  })
}

if (import.meta.main) {
  const mode = process.argv[2]
  if (mode === 'sql') console.log(JSON.stringify(sql()))
  else {
    assert.ok(['history', 'current'].includes(mode), 'use sql, history or current')
    const lines = readFileSync(0, 'utf8').split(/\r?\n/)
    console.log(JSON.stringify(mode === 'history' ? history(lines) : current(lines)))
  }
}
