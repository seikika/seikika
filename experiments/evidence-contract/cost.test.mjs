import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { crateIds } from './candidate/live.mjs'
import { cli } from './economics.mjs'
import { history, current, sql } from './cost.mjs'

const timer = seconds => 'seikika: still running connectors rust-coverage, surfaces after ' + seconds + ' s; --skip ...'

test('each watchdog sequence is one visible pass, including a buffered repeat', () => {
  // Watchdog seconds extracted from the three pre-pilot job logs.
  assert.deepEqual(history([15, 75, 135, 15, 75, 15, 75].map(timer)), [135, 75, 75])
  assert.deepEqual(history([15, 75, 135, 195, 255, 15, 75, 135, 15, 75, 135].map(timer)), [255, 135, 135])
  assert.deepEqual(history([15, 75, 135, 195, 15, 75, 15, 75, 15, 75].map(timer)), [195, 75, 75, 75])
  assert.throws(() => history([timer(75)]))
  assert.throws(() => history([]))
})

test('one capture per collector with one successful attempt and the same receipt at each read', () => {
  const steps = crateIds.map(name => ({
    event: 'execution', connector: 'rust-coverage', crate: name.slice(6), exit: 0,
  }))
  const capture = {
    event: 'capture', connector: 'rust-coverage', records: 6,
    sha256: 'a'.repeat(64), elapsedMs: 10, bytes: 80,
  }
  const read = {
    event: 'acquisition', connector: capture.connector, records: 6,
    sha256: capture.sha256, outcome: 'reused', attempt: 'same',
  }
  const others = ['maintainer-python', 'maintainer-shell', 'py-coverage', 'js-coverage']
    .flatMap(connector => [capture, read, read, read, read].map(row => ({ ...row, connector })))
  const check = events => current(events.map(e => '2026-12-18T12:00:00Z ' + JSON.stringify(e)))
  const ok = [...others, ...steps, capture, read, read, read, read]
  assert.equal(check(ok).summary['rust-coverage'].reads, 4)
  assert.equal(current(['seikika assess check: not running rust-coverage, surfaces (irrelevant)',
    ...ok.slice(0, -1).map(e => JSON.stringify(e))]).summary['rust-coverage'].reads, 3)
  for (const bad of [
    [], ok.slice(1), ok.slice(0, -1), [...ok, steps[0]], [...ok, capture],
    ok.map(e => e === steps[0] ? steps[1] : e), [...ok, others[1]],
    [...ok, read], ok.map(e => e === steps[0] ? { ...e, exit: 1 } : e),
    [...ok.slice(0, -1), { ...read, sha256: 'b'.repeat(64) }],
    [...ok.slice(0, -1), { ...read, attempt: 'new' }],
    [...ok.slice(0, -1), { ...read, outcome: 'live' }],
  ]) assert.throws(() => check(bad))
  assert.throws(() => current([...ok.map(e => JSON.stringify(e)), timer(15)]))
})

test('five reports preserve scores across SQL, warm verification and offline reads', {
  skip: process.env.CI || existsSync(cli) ? false : 'build the source CLI for this check',
}, t => {
  const rows = sql()
  assert.deepEqual(rows.map(r => r.reads), [5, 1, 5, 0, 2])
  assert.deepEqual(rows.map(r => r.dispatches), [5, 1, 5, 0, 2])
  assert.ok(rows[1].cacheBytes > 0)
  assert.ok(rows[3].exportBytes > 0)
  t.diagnostic(JSON.stringify(rows))
})
