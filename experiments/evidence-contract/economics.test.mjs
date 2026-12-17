import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { cli, measure } from './economics.mjs'

test('the real Runner lints once across ten coordinated captures and never during replay', {
  skip: process.env.CI || existsSync(cli) ? false : 'build the debug CLI and Runner for this integration test',
}, t => {
  const result = measure()
  t.diagnostic(JSON.stringify(result))
  assert.deepEqual(result.runs.map(row => row.lintStarts), [10, 1, 0])
  assert.ok(result.packetBytes > 0)
})
