// Narrow CloudEvents 1.0 structured JSON trial. Only the consumer projects facts.
// https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/formats/json-format.md
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { MIMEType } from 'node:util'

const maxPacket = 4 * 1024 * 1024

export function encode({ meta, native }) {
  const { source, id, subject, time, type, mediaType, digest } = meta
  assert(Object.keys(meta).length === 7 && [source, id, subject, time, type, mediaType, digest]
    .every(s => typeof s === 'string' && s.length && s.isWellFormed() && !/\p{Cc}/u.test(s)))
  assert(URL.canParse(source) && !/\s/u.test(source), 'expected absolute source URI')
  assert(new Date(time).toISOString() === time, 'expected UTC with milliseconds')
  new MIMEType(mediaType)
  assert(Buffer.isBuffer(native) && native.length <= maxPacket)
  assert(createHash('sha256').update(native).digest('hex') === digest, 'native digest mismatch')
  const packet = Buffer.from(JSON.stringify({
    specversion: '1.0', source, id, subject, time, type,
    datacontenttype: mediaType, sha256: digest, data_base64: native.toString('base64'),
  }))
  assert(packet.length <= maxPacket)
  return { packet }
}

export function decode({ packet, sidecar }, keys, project) {
  assert(sidecar === undefined && Buffer.isBuffer(packet) && packet.length <= maxPacket)
  const { source, id, subject, time, type, datacontenttype, sha256, data_base64 } = JSON.parse(packet)
  const meta = { source, id, subject, time, type, mediaType: datacontenttype, digest: sha256 }
  assert(typeof data_base64 === 'string')
  const native = Buffer.from(data_base64, 'base64')
  // Require our exact encoding to reject duplicate fields, unknown attributes,
  // malformed UTF-8 and permissive base64 decoding before invoking a parser.
  assert(encode({ meta, native }).packet.equals(packet), 'unsupported CloudEvents encoding')
  // A parser may reuse its input buffer. Preserve the verified material for replay.
  return { meta, native, facts: project(Buffer.from(native), { ...meta }) }
}

export function challenge(input, keys, project) {
  const { packet } = encode(input)
  const event = JSON.parse(packet)
  const read = changes => decode({ packet: Buffer.from(JSON.stringify({ ...event, ...changes })) }, keys, project)
  assert.throws(() => read({ data_base64: Buffer.concat([input.native, Buffer.of(1)]).toString('base64') }),
    /native digest mismatch/)
  assert.throws(() => read({ data_base64: event.data_base64 + ' ' }), /unsupported CloudEvents encoding/)
  assert.throws(() => read({ data: {} }), /unsupported CloudEvents encoding/)
  const duplicate = Buffer.from('{"id":"duplicate",' + packet.toString().slice(1))
  assert.throws(() => decode({ packet: duplicate }, keys, project), /unsupported CloudEvents encoding/)
  const replay = decode({ packet }, keys, (bytes, context) => {
    bytes.fill(0)
    context.id = ''
    return {}
  })
  assert.deepEqual(replay.native, input.native)
  assert.deepEqual(replay.meta, input.meta)
  // The content digest provides no origin authentication. A separate trusted pin
  // must cover the context as well as the bytes before any admission decision.
  const forged = { ...event, id: event.id + '-relabelled' }
  const result = decode({ packet: Buffer.from(JSON.stringify(forged)) }, keys, () => ({}))
  assert.notEqual(result.meta.id, input.meta.id)
}
