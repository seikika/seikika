import assert from 'node:assert/strict'
import { createHash, generateKeyPairSync, sign, verify } from 'node:crypto'

// Narrow DSSE profile matching verification/core/src/signatures.rs. Only
// the controller's key is trusted. The native export is the in-toto subject.
const payloadType = 'application/vnd.in-toto+json'
const statementType = 'https://in-toto.io/Statement/v1'
const predicateType = 'https://example.invalid/observation/draft'
const maxPacketBytes = 1024 * 1024
const json = value => Buffer.from(JSON.stringify(value))
const object = value => value !== null && typeof value === 'object' && !Array.isArray(value)

function fields(value, ...names) {
  assert(object(value) && Object.keys(value).length === names.length &&
    names.every(name => Object.hasOwn(value, name)), 'unexpected fields')
}

function parse(bytes) {
  const value = JSON.parse(bytes.toString('utf8'))
  // Restrict the trial to compact round-trippable JSON. This rejects
  // duplicate fields and lossy decoding independently of authentication.
  assert(json(value).equals(bytes), 'ambiguous JSON')
  return value
}

function unbase64(text) {
  assert(typeof text === 'string')
  const bytes = Buffer.from(text, 'base64')
  assert(bytes.toString('base64') === text, 'invalid base64')
  return bytes
}

function pae(payload) {
  const header = `DSSEv1 ${Buffer.byteLength(payloadType)} ${payloadType} ${payload.length} `
  return Buffer.concat([Buffer.from(header), payload])
}

function seal(statement, privateKey) {
  assert(privateKey.asymmetricKeyType === 'ed25519')
  const bytes = json(statement)
  assert.deepEqual(parse(bytes), statement)
  const sig = sign(null, pae(bytes), privateKey).toString('base64')
  return json({ payloadType, payload: bytes.toString('base64'), signatures: [{ sig }] })
}

function check({ meta, facts }) {
  fields(meta, 'source', 'id', 'subject', 'time', 'type', 'mediaType')
  assert(Object.values(meta).every(value => typeof value === 'string' && value.length > 0))
  assert(URL.canParse(meta.source) && new Date(meta.time).toISOString() === meta.time)
  assert(object(facts))
}

export function encode({ meta: { digest, ...meta }, facts, native }, { privateKey }) {
  assert(createHash('sha256').update(native).digest('hex') === digest, 'source digest mismatch')
  const predicate = { meta, facts }
  check(predicate)
  const subject = [{ digest: { sha256: digest } }]
  const packet = seal({ _type: statementType, subject, predicateType, predicate }, privateKey)
  assert(packet.length <= maxPacketBytes)
  return { packet }
}

export function decode({ packet, sidecar }, { publicKey }) {
  assert(sidecar === undefined && Buffer.isBuffer(packet) && packet.length <= maxPacketBytes)
  const envelope = parse(packet)
  fields(envelope, 'payloadType', 'payload', 'signatures')
  const { signatures } = envelope
  assert(envelope.payloadType === payloadType && Array.isArray(signatures) && signatures.length === 1)
  fields(signatures[0], 'sig')
  const bytes = unbase64(envelope.payload)
  assert(publicKey.asymmetricKeyType === 'ed25519')
  assert(verify(null, pae(bytes), publicKey, unbase64(signatures[0].sig)), 'bad signature')

  const statement = parse(bytes)
  fields(statement, '_type', 'subject', 'predicateType', 'predicate')
  assert(statement._type === statementType && statement.predicateType === predicateType)
  const { subject, predicate } = statement
  assert(Array.isArray(subject) && subject.length === 1)
  fields(subject[0], 'digest')
  fields(subject[0].digest, 'sha256')
  const digest = subject[0].digest.sha256
  assert(typeof digest === 'string' && /^[0-9a-f]{64}$/.test(digest))
  fields(predicate, 'meta', 'facts')
  check(predicate)
  return { meta: { ...predicate.meta, digest }, facts: predicate.facts }
}

// Include correctly signed but incompatible statements so a signature alone
// cannot make these controls pass.
export function challenge(input, keys) {
  const bundle = encode(input, keys)
  assert.deepEqual(decode(bundle, keys), { meta: input.meta, facts: input.facts })
  assert.throws(() => encode({ ...input, native: Buffer.concat([input.native, Buffer.of(1)]) }, keys))
  assert.throws(() => decode(bundle, generateKeyPairSync('ed25519')))
  assert.throws(() => decode({ ...bundle, sidecar: input.native }, keys))
  const envelope = JSON.parse(bundle.packet)
  const bytes = Buffer.from(envelope.payload, 'base64')
  const message = Buffer.from(`DSSEv1 28 application/vnd.in-toto+json ${bytes.length} ${bytes}`)
  assert(verify(null, message, keys.publicKey, Buffer.from(envelope.signatures[0].sig, 'base64')))
  const statement = JSON.parse(bytes)
  const wrong = { ...input, facts: { forged: !input.facts.forged } }
  const changed = { ...statement, predicate: { ...statement.predicate, facts: wrong.facts } }
  assert.throws(() => decode({ packet: json({ ...envelope, payload: json(changed).toString('base64') }) }, keys))
  // A trusted signer can still assert false facts for the very same export.
  // Detecting that requires an independent projection of retained native bytes.
  assert.deepEqual(decode(encode(wrong, keys), keys), { meta: input.meta, facts: wrong.facts })
  assert.throws(() => decode({ packet: json({ ...envelope, signatures: [] }) }, keys))
  for (const patch of [
    { _type: 'https://in-toto.io/Statement/v0.1' },
    { predicateType: 'https://example.invalid/unknown' },
    { subject: [...statement.subject, ...statement.subject] },
    { predicate: { ...statement.predicate, facts: [] } },
  ]) {
    const packet = seal({ ...statement, ...patch }, keys.privateKey)
    assert.throws(() => decode({ packet }, keys))
  }
}
