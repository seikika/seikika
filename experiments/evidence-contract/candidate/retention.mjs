// A trusted, single-process controller owns one temporary archive per grant.
// Scope and reader are authenticated labels supplied by that controller.
// No caller-provided names become paths. Unlink affects this local copy only.
import assert from 'node:assert/strict'
import { hash } from 'node:crypto'
import {
  closeSync, constants, existsSync, fstatSync, mkdtempDisposableSync,
  openSync, readSync, unlinkSync, writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

export class Archive {
  #directory
  #grant
  #clock
  #receipt
  #withdrawn = false

  constructor({ scope, reader, consent, expires }, clock) {
    assert(typeof scope === 'string' && scope.length && typeof reader === 'string' && reader.length)
    this.#grant = { scope, reader, consent, expires }
    this.#clock = clock
    this.#directory = mkdtempDisposableSync(join(tmpdir(), 'observation-'))
  }

  get file() { return join(this.#directory.path, 'native') }

  retain(bytes) {
    assert(this.#grant.consent === true, 'no consent')
    this.sweep()
    assert(!this.#withdrawn && !this.#receipt, 'unavailable')
    assert(Buffer.isBuffer(bytes) && bytes.length > 0 && bytes.length <= 64 * 1024 * 1024)
    writeFileSync(this.file, bytes, { flag: 'wx', mode: 0o600 })
    this.#receipt = { size: bytes.length, digest: hash('sha256', bytes) }
  }

  read(scope, reader) {
    assert(scope === this.#grant.scope && reader === this.#grant.reader, 'denied')
    this.sweep()
    assert(this.#receipt && !this.#withdrawn, 'unavailable')
    const fd = openSync(this.file, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
    try {
      const stat = fstatSync(fd)
      assert(stat.isFile() && stat.nlink === 1 && (stat.mode & 0o077) === 0)
      assert(stat.size === this.#receipt.size)
      const bytes = Buffer.alloc(stat.size)
      let offset = 0
      while (offset < bytes.length) {
        const count = readSync(fd, bytes, offset, bytes.length - offset)
        assert(count > 0, 'truncated')
        offset += count
      }
      assert(hash('sha256', bytes) === this.#receipt.digest, 'digest mismatch')
      return bytes
    } finally {
      closeSync(fd)
    }
  }

  sweep() {
    const now = this.#clock()
    assert(Number.isSafeInteger(now) && now >= 0 && Number.isSafeInteger(this.#grant.expires))
    if (now >= this.#grant.expires) this.withdraw()
  }

  withdraw() {
    this.#withdrawn = true
    if (this.#receipt) unlinkSync(this.file)
    this.#receipt = undefined
  }

  close() {
    this.#withdrawn = true
    this.#directory.remove()
  }
}

export function exerciseRetention(native = Buffer.from('private example'), verify = () => {}) {
  let now = 10
  const grant = { scope: 'trial', reader: 'auditor', expires: 20, consent: true }
  const clock = () => now
  const stores = []
  function open(policy) {
    const store = new Archive(policy, clock)
    stores.push(store)
    return store
  }
  let denied = 0
  function refuse(action, reason) {
    assert.throws(action, reason)
    denied++
  }
  try {
    const disabled = open({ ...grant, consent: false })
    refuse(() => disabled.retain(native), /no consent/)
    assert(!existsSync(disabled.file))
    const original = open(grant)
    const other = open({ ...grant, scope: 'other' })
    original.retain(native)
    other.retain(Buffer.of(1))
    refuse(() => original.read('other', grant.reader), /denied/)
    refuse(() => original.read(grant.scope, 'outsider'), /denied/)
    const replay = () => original.read(grant.scope, grant.reader)
    const restored = replay()
    assert(restored.equals(native))
    verify(restored)
    original.withdraw()
    refuse(replay, /unavailable/)
    assert(!existsSync(original.file))
    const second = () => other.read('other', grant.reader)
    assert(second().equals(Buffer.of(1)))
    now = grant.expires
    refuse(second, /unavailable/)
    assert(!existsSync(other.file))
    return {
      retainedBytes: restored.length, replayed: true, denied,
      expired: true, withdrawn: true, unlinked: true,
    }
  } finally {
    for (const store of stores) store.close()
  }
}
