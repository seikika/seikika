import assert from 'node:assert/strict'
import { exerciseSites, samples } from './index.mjs'

// Check the fixed 76/82/91 stream used by both the standalone and integrated drills.
export async function verifySites(observations = samples) {
  const sites = await exerciseSites(observations)
  assert.deepEqual(sites.map(site => site.transport), ['file spool', 'stdin'])
  assert.deepEqual(sites.map(site => site.backend), ['atomic rename', 'SQLite'])
  assert.deepEqual(sites.map(site => site.decisions), ['fail/pass/pass', 'fail/fail/pass'])
  assert.deepEqual(sites.map(site => site.revoked), ['unknown/pass/pass', 'unknown/fail/pass'])
  for (const site of sites) {
    assert.equal(site.accepted, 3)
    assert.equal(site.crashes, 2)
    assert.equal(site.retries, 2)
    assert.equal(site.retryAfterRevocation, 'unknown', 'a retry cannot reauthorize a revoked observation')
    assert.equal(site.replayed, 1)
    assert.equal(site.rejected, 6)
    assert.equal(site.gaps, 2)
    assert.equal(site.values, '76/82/91')
  }

  const repeated = structuredClone(observations)
  repeated[2].meta.id = repeated[0].meta.id
  await assert.rejects(exerciseSites(repeated), /duplicate observation/)
  const expired = structuredClone(observations)
  expired[0].meta.time = '2025-01-01T00:00:00.000Z'
  await assert.rejects(exerciseSites(expired), /clock window/)
  const foreign = structuredClone(observations)
  foreign[0].meta.source = 'urn:trial:other'
  await assert.rejects(exerciseSites(foreign), /mixed streams/)
  return sites
}
