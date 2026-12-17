// Local drill, never a service. The controller installs fixed plans and public
// keys out of band. A courier carries only signed packets across loopback.
import assert from 'node:assert/strict'
import { execFileSync, fork } from 'node:child_process'
import { createPublicKey, generateKeyPairSync, sign } from 'node:crypto'
import { once } from 'node:events'
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Ledger } from './admission.mjs'
import { canonical, digest, intent } from './wire.mjs'

const red = ['red', 'portal', 'component', 'adapter', 'source', 'coverage']
const blue = red.with(0, 'blue')

function plan(producer, generation, delivery, scope = red, minor = 2) {
  return {
    minor, scope, task: digest('coverage'), subject: 'rev', generation, delivery,
    mode: 'snapshot', drops: [], parts: [{ producer, measurement: delivery, ids: ['lib'] }],
  }
}

const plans = {
  left: plan('west', 1, 'left'),
  right: plan('east', 1, 'right'),
  lost: plan('west', 2, 'lost'),
  compatible: plan('east', 3, 'compatible', red, 0),
  foreign: plan('west', 1, 'foreign', blue),
  isolated: plan('east', 1, 'lost', blue, 0),
}

function produce(producer) {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519')
  const packets = {}
  for (const [id, request] of Object.entries(plans)) {
    if (request.parts[0].producer !== producer) continue
    const body = canonical({
      version: [0, request.minor], requires: [], intent: intent(request), index: 0,
      status: 'complete', captured: 100, extensions: {},
      rows: [{ id: 'lib', at: 100, value: producer === 'west' ? 0 : 100 }],
    })
    packets[id] = { body, signature: sign(null, Buffer.from(body), privateKey).toString('base64') }
  }
  return { key: publicKey.export({ type: 'spki', format: 'pem' }), packets }
}

const signal = () => AbortSignal.timeout(10000)
const message = async child => (await once(child, 'message', { signal: signal() }))[0]

async function receive() {
  const { file, minor, keys, race } = await message(process)
  const grant = (producer, scope) => ({
    producer, scope, key: createPublicKey(keys[producer]), modes: ['snapshot'],
  })
  const db = new Ledger(file, { minor, now: 100, maxAge: 60,
    trust: [grant('west', red), grant('east', red), grant('east', blue)] })
  let barrier = race
  const server = createServer(async (req, res) => {
    const id = req.url.slice(1)
    if (req.method !== 'POST' || !Object.hasOwn(plans, id)) return res.writeHead(404).end()
    try {
      let bytes = ''
      for await (const chunk of req) {
        bytes += chunk
        assert(bytes.length <= 4096)
      }
      const { body, signature } = JSON.parse(bytes)
      if (barrier) {
        barrier = false
        process.send('ready')
        assert.equal(await message(process), 'commit')
      }
      const outcome = db.accept(plans[id], [{ body, signature: Buffer.from(signature, 'base64') }])
      if (id === 'lost' && outcome === 'accepted') return res.destroy()
      res.end(outcome)
    } catch (error) {
      if (error.errcode === 5) return res.writeHead(503).end('busy')
      if (/unexpected generation/.test(error.message)) return res.writeHead(409).end('stale')
      if (/unauthorized/.test(error.message)) return res.writeHead(403).end('forbidden')
      res.writeHead(500).end('unexpected rejection')
    }
  })
  process.once('disconnect', () => {
    server.close()
    server.closeAllConnections()
    db.close()
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  let view
  try { view = db.view(red) } catch (error) {
    assert.match(error.message, /unsupported version/)
    view = 'incompatible'
  }
  process.send({ port: server.address().port, view, blue: db.view(blue),
    samples: db.samples(red), generations: db.history(red).map(row => row.plan.generation) })
}

function publisher(name) {
  return JSON.parse(execFileSync(process.execPath, [import.meta.filename, '--produce', name], { timeout: 10000 }))
}

async function compete(left, right) {
  const pair = [left, right]
  const release = Promise.all(pair.map(r => message(r.child))).then(messages => {
    assert.deepEqual(messages, ['ready', 'ready'])
    for (const r of pair) r.child.send('commit')
  })
  const [a, b] = await Promise.all([left.post('left'), right.post('right'), release])
  assert.equal([a, b].filter(x => x === 'accepted').length, 1)
  const loser = a === 'accepted' ? 'right' : 'left'
  assert(['busy', 'stale'].includes(a === 'accepted' ? b : a))
  assert.equal(await left.post(loser), 'stale')
  return a === 'accepted' ? 0 : 100
}

async function drill(dir) {
  const west = publisher('west'), east = publisher('east')
  const keys = { west: west.key, east: east.key }
  const packets = { ...west.packets, ...east.packets }
  const file = join(dir, 'ledger.db'), backup = join(dir, 'backup.db')
  const live = new Set()
  async function start(minor = 2, race = false) {
    const child = fork(import.meta.filename, ['--receive'])
    live.add(child)
    child.send({ file, keys, minor, race })
    const state = await message(child)
    return { child, ...state, async post(id) {
      const response = await fetch('http://127.0.0.1:' + state.port + '/' + id, {
        method: 'POST', body: JSON.stringify(packets[id]), signal: signal(),
      })
      return response.text()
    } }
  }
  async function stop() {
    await Promise.all([...live].map(async child => {
      const exit = once(child, 'exit', { signal: signal() })
      child.disconnect()
      assert.equal((await exit)[0], 0)
      live.delete(child)
    }))
  }
  try {
    const left = await start(2, true), right = await start(2, true)
    const score = await compete(left, right)
    assert.equal(await left.post('foreign'), 'forbidden')
    assert.equal(await right.post('isolated'), 'accepted')
    await stop()
    copyFileSync(file, backup) // Quiescent database with no writers.
    const receiver = await start()
    assert.deepEqual(receiver.view, { lib: score })
    assert.deepEqual(receiver.blue, { lib: 100 })
    assert.equal(receiver.samples, 1)
    await assert.rejects(receiver.post('lost'), /fetch failed/)
    await stop()
    const restarted = await start()
    assert.deepEqual(restarted.view, { lib: 0 })
    assert.equal(restarted.samples, 2)
    assert.equal(await restarted.post('lost'), 'retry')
    await stop()

    // Restore an older backup and replay the retained delivery from the courier.
    copyFileSync(backup, file)
    const restored = await start()
    assert.deepEqual(restored.view, { lib: score })
    assert.equal(restored.samples, 1)
    await assert.rejects(restored.post('lost'), /fetch failed/)
    assert.equal(await restored.post('lost'), 'retry')
    const old = await start(0)
    assert.equal(old.view, 'incompatible')
    assert.deepEqual(old.blue, { lib: 100 })
    assert.equal(await restored.post('compatible'), 'accepted')
    await stop()
    const recovered = await start(0)
    assert.deepEqual(recovered.view, { lib: 100 })
    assert.deepEqual(recovered.generations, [1, 2, 3])
    assert.deepEqual(recovered.blue, { lib: 100 })
    assert.equal(recovered.samples, 3)
    await stop()
    return { writers: 2, committed: receiver.samples, staleWriters: 1, lostAcks: 2, retries: 2,
      backupRestored: true, oldReaderRecovered: true, tenants: 2, samples: recovered.samples }
  } finally {
    // A failed assertion or timeout must also leave no process using the database.
    await Promise.all([...live].map(async child => {
      if (child.exitCode !== null || child.signalCode !== null) return
      const exit = once(child, 'exit', { signal: signal() })
      child.kill('SIGKILL')
      await exit
    }))
  }
}

if (import.meta.main) {
  if (process.argv[2] === '--produce') console.log(JSON.stringify(produce(process.argv[3])))
  else if (process.argv[2] === '--receive') await receive()
  else {
    const dir = mkdtempSync(join(tmpdir(), 'evidence-deployment-'))
    try { console.log(JSON.stringify(await drill(dir))) }
    finally { rmSync(dir, { recursive: true }) }
  }
}
