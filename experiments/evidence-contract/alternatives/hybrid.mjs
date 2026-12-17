// OCI 1.1 content descriptors. Inline the projection and detach the native blob.
// A trusted caller must pin the packet. A digest alone cannot identify a writer.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'

const projection = 'application/vnd.seikika.lab.projection.v0+json'
const json = value => Buffer.from(JSON.stringify(value))

function parse(bytes) {
  assert(Buffer.isBuffer(bytes))
  const value = JSON.parse(bytes.toString('utf8'))
  // Require the writer's compact encoding, rejecting duplicate keys and lossy UTF-8.
  assert(json(value).equals(bytes))
  return value
}

function descriptor(mediaType, bytes) {
  assert(Buffer.isBuffer(bytes))
  const digest = 'sha256:' + createHash('sha256').update(bytes).digest('hex')
  return { mediaType, digest, size: bytes.length }
}

function inline(bytes) {
  return json({ ...descriptor(projection, bytes), data: bytes.toString('base64') })
}

function check({ source, id, subject, time, type, mediaType, digest, ...extra }, facts) {
  assert.deepEqual(extra, {})
  for (const field of [source, id, subject, time, type, mediaType]) {
    assert(typeof field === 'string' && field.length > 0)
  }
  assert(typeof digest === 'string' && /^[0-9a-f]{64}$/.test(digest))
  assert(facts && typeof facts === 'object' && !Array.isArray(facts))
}

export function encode({ meta, facts, native }) {
  check(meta, facts)
  const blob = descriptor(meta.mediaType, native)
  assert(blob.digest === 'sha256:' + meta.digest)
  const bytes = json({ meta, facts, blob })
  assert.deepEqual(parse(bytes), { meta, facts, blob })
  return { packet: inline(bytes), sidecar: Buffer.from(native) }
}

export function decode({ packet, sidecar }) {
  const { data } = parse(packet)
  assert(typeof data === 'string')
  const bytes = Buffer.from(data, 'base64')
  assert(inline(bytes).equals(packet))
  const { meta, facts, blob, ...extra } = parse(bytes)
  assert.deepEqual(extra, {})
  check(meta, facts)
  const { size } = blob
  assert(Number.isSafeInteger(size) && size >= 0)
  assert.deepEqual(blob, { mediaType: meta.mediaType, digest: 'sha256:' + meta.digest, size })
  // Missing native material still permits a typed read. Never ignore corruption
  // or resolve untrusted locations when a caller requests a native replay.
  if (sidecar === undefined) return { meta, facts }
  assert.deepEqual(descriptor(meta.mediaType, sidecar), blob)
  return { meta, facts, native: Buffer.from(sidecar) }
}

export function challenge(input) {
  const { packet, sidecar } = encode(input)
  const outer = parse(packet)
  const inner = parse(Buffer.from(outer.data, 'base64'))
  assert.throws(() => decode({ packet, sidecar: Buffer.concat([sidecar, Buffer.of(0)]) }))
  if (sidecar.length) {
    const swapped = Buffer.from(sidecar)
    swapped[0] ^= 1
    assert.throws(() => decode({ packet, sidecar: swapped }))
  }
  assert.throws(() => decode({ packet: json({ ...outer, data: outer.data + ' ' }) }))
  assert.throws(() => decode({ packet: json({ ...outer, size: outer.size + 1 }) }))
  const blob = { ...inner.blob, digest: 'sha256:' + '0'.repeat(64) }
  assert.throws(() => decode({ packet: inline(json({ ...inner, blob })) }))
  assert.deepEqual(decode({ packet }), { meta: input.meta, facts: input.facts })
}
