import assert from 'node:assert/strict'
import test from 'node:test'
import { simulate } from './topologies.mjs'

test('each topology preserves the number of distinct measurements per destination', async () => {
  const results = await simulate(37)
  const byId = Object.fromEntries(results.map(r => [r.id, r]))
  assert.equal(Object.keys(byId).length, 14)
  assert.deepEqual(results.map(r => r.samples), [1, 1, 1, 3, 4, 1, 1, 2, 3, 2, 2, 2, 1, 39])
  for (const result of results) {
    assert.equal(result.seed, 37)
    assert(result.deliveries > result.rejected + result.retries)
    assert(result.checks.length > 0)
    assert.equal(result.trace.length, result.executions + result.deliveries)
    for (const [i, entry] of result.trace.entries()) {
      assert(['execute', 'accept', 'retry', 'reject'].includes(entry.event))
      assert.equal(entry.executions + entry.deliveries, i + 1)
      assert.match(entry.detail, /^[a-z0-9-]+(?: [a-z0-9-]+){0,8}$/)
    }
    for (const key of ['executions', 'deliveries', 'retries', 'samples', 'rejected']) {
      assert.equal(result.trace.at(-1)[key], result[key])
    }
  }
  assert.equal(byId.artifact.executions, 0)
  assert.equal(byId.matrix.rejected, 1)
  assert.equal(byId.distributed.retries, 1)
  for (const provider of ['artifacts', 'pipelines', 'analysis', 'uploads', 'findings', 'tickets', 'metrics']) {
    assert(byId.polling.checks.some(check => check.startsWith(provider + ' ')), provider)
  }
  assert.equal(byId.webhooks.retries, 1)
  assert.deepEqual(byId.webhooks.trace.map(entry => entry.event),
    ['execute', 'execute', 'execute', 'accept', 'retry', 'reject', 'accept', 'accept'])
  assert.equal(byId.hybrid.executions, 13)
  assert.deepEqual(await simulate(37), results)
})

test('invalid seeds fail before any work is dispatched', async () => {
  for (const seed of [NaN, -1, 2 ** 32, 0.123]) await assert.rejects(simulate(seed), /seed/)
})
