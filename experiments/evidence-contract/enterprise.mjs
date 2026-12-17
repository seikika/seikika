import assert from 'node:assert/strict'
import { copyFileSync } from 'node:fs'
import { join } from 'node:path'
import { negotiate } from './wire.mjs'

function address(portal, team, tenant = 'tenant') {
  return [tenant, portal, team, 'checks', 'build', 'coverage']
}

function revoke(db, producer, scope) {
  db.policy.trust = db.policy.trust.filter(grant =>
    grant.producer !== producer || JSON.stringify(grant.scope) !== JSON.stringify(scope))
  assert.throws(() => db.view(scope), /unauthorized/)
}

export function federation(t, parent) {
  const scope = address('parent', 'child')
  const producer = 'child'
  t.authorize(parent, scope, producer)
  const first = t.run({ lib: t.value }, producer)
  t.publish(parent, first, 1, { scope })
  const previous = t.plan([first], 1, { scope })
  const replay = t.sign(previous, [first])
  revoke(parent, producer, scope)
  t.keys.delete(producer)
  t.authorize(parent, scope, producer)
  assert.throws(() => t.deliver(parent, previous, replay), /unauthorized/)
  assert.throws(() => parent.view(scope), /unauthorized/)
  const second = t.run({ lib: 50 }, producer)
  t.publish(parent, second, 2, { scope })
  assert.deepEqual(parent.view(scope), second.values)
  assert.throws(() => t.publish(parent, second, 3, { scope, mode: 'delete' }), /unauthorized/)
  return ['Revocation invalidated cached input', 'New key required a fresh checkpoint', 'Delete denied']
}

export function tenants(t, db) {
  const a = address('repo', 'team', 'red')
  const b = address('repo', 'team', 'blue')
  t.authorize(db, a, 'red')
  t.authorize(db, b, 'blue')
  const red = t.run({ lib: 0 }, 'red')
  const blue = t.run({ lib: 100 }, 'blue')
  t.publish(db, red, 1, { scope: a })
  t.publish(db, blue, 1, { scope: b })
  // Even a correctly signed publication cannot be redirected across tenants.
  assert.throws(() => t.publish(db, red, 2, { scope: b }), /unauthorized/)
  assert.deepEqual(db.view(a), red.values)
  assert.deepEqual(db.view(b), blue.values)
  return ['Same IDs and delivery numbers isolated by scope', 'Cross-tenant overwrite denied']
}

// A federation relay republishes only the allowed field from its local projection.
// It has its own grant at the next hop. These tests model explicit operator consent.
function relay(t, origin, destination, source, from, scope, producer, generation = 1) {
  const { lib } = origin.view(from)
  const published = { ...source, values: { lib }, producer }
  const minor = negotiate([[0, 1, 2], [0, 1, 2].filter(v => v <= destination.policy.minor)])
  t.authorize(destination, scope, producer)
  t.publish(destination, published, generation, { scope, minor })
  assert.deepEqual(destination.view(scope), { lib: source.values.lib })
  return published
}

function deploy(t, team, division, root, index) {
  const id = 'team-' + index
  const local = address(id, id)
  const regional = address(division.id, id)
  const global = address('enterprise', id)
  const producer = ['developer', 'provider', 'ci'][index % 3] + '-' + index
  const source = t.run({ lib: (t.value + index) % 101, private: 1 }, producer)
  t.authorize(team, local, producer)
  t.publish(team, source, 1, { scope: local })
  const summary = relay(t, team, division.db, source, local, regional, id)
  relay(t, division.db, root, summary, regional, global, division.id)
  return { id, local, regional, global, producer, source }
}

export function hybrid(t) {
  const file = name => join(t.dir, name + '.db')
  const root = t.store(file('root'))
  const divisions = [0, 1, 2].map(minor => ({
    id: 'division-' + minor, db: t.store(file('division-' + minor), minor),
  }))
  const teams = Array.from({ length: 12 }, (_, i) => t.store(file('team-' + i)))
  const deployments = teams.map((team, i) => deploy(t, team, divisions[i % 3], root, i))
  for (const [i, { regional }] of deployments.entries()) {
    assert.equal(divisions[i % 3].db.history(regional)[0].plan.minor, i % 3)
  }
  // Take a quiescent backup of a team database and reopen it with separately held grants.
  const { id, local, regional, global, producer, source } = deployments[0]
  teams[0].close()
  t.dbs.delete(teams[0])
  copyFileSync(file('team-0'), file('restored'))
  const restored = t.store(file('restored'))
  t.authorize(restored, local, producer)
  assert.deepEqual(restored.view(local), source.values)
  assert.equal(t.publish(restored, source, 1, { scope: local }), 'retry')

  // Move a repository, change CI provider and roll one division forward independently.
  const [old, next] = divisions
  revoke(restored, producer, local)
  revoke(old.db, id, regional)
  revoke(root, old.id, global)
  next.db.policy.minor = 2
  const moved = address(next.id, id)
  const replacement = t.run({ lib: 99, private: 0 }, 'replacement-ci')
  t.authorize(restored, local, replacement.producer)
  t.publish(restored, replacement, 2, { scope: local })
  const summary = relay(t, restored, next.db, replacement, local, moved, id)
  relay(t, next.db, root, summary, moved, global, next.id, 2)
  assert.equal(next.db.history(moved)[0].plan.minor, 2)
  assert.throws(() => old.db.view(regional), /unauthorized/)
  assert.deepEqual(root.view(global), { lib: 99 })
  assert.deepEqual(root.view(deployments[1].global), { lib: deployments[1].source.values.lib })
  return ['12 teams, three divisions and one root exchanged scoped summaries',
    'Backup reopened and retry deduplicated', 'Old path revoked before transfer',
    'CI provider and draft changed without exposing private fields']
}
