// The offline reader publishes its whole three-entry journal by atomic rename.
import assert from 'node:assert/strict'
import { createPublicKey } from 'node:crypto'
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { digest, verifyBatch } from '../wire.mjs'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
const { plans, pins, threshold, policy, index, crash } = load('config.json')
for (const grant of policy.trust) {
  grant.key = createPublicKey({ format: 'der', type: 'spki', key: Buffer.from(grant.key, 'base64') })
}

function verify(packet, position) {
  try {
    assert.deepEqual(Object.keys(packet).sort(), ['body', 'signature'])
    const signature = Buffer.from(packet.signature, 'base64')
    assert.equal(signature.toString('base64'), packet.signature)
    const [{ rows, captured }] = verifyBatch(plans[position], [{ body: packet.body, signature }], policy)
    const { at, value } = rows[0]
    const { observation } = JSON.parse(packet.body).extensions
    assert.equal(at, captured)
    assert.equal(digest(JSON.stringify([observation, at, value])), pins[position])
    return value
  } catch (error) {
    if (error instanceof assert.AssertionError || error instanceof SyntaxError || error instanceof TypeError) return null
    throw error
  }
}

const journal = existsSync('journal.json') ? load('journal.json') : []
function accept(packet) {
  if (index === null) return 'read'
  if (verify(packet, index) === null) return 'rejected'
  if (index > journal.length) return 'gap'
  if (index < journal.length) return packet.body === journal[index].body ? 'retry' : 'conflict'
  journal.push(packet)
  writeFileSync('journal.next', JSON.stringify(journal), { flush: true })
  if (crash === 'before') process.kill(process.pid, 'SIGKILL')
  renameSync('journal.next', 'journal.json')
  if (crash === 'after') process.kill(process.pid, 'SIGKILL')
  return 'accepted'
}

const status = accept(load('inbox.json'))
const values = journal.map(verify)
const decisions = values.map(value => {
  if (value === null) return 'unknown'
  return value >= threshold ? 'pass' : 'fail'
})
console.log(JSON.stringify({ status, values, decisions }))
