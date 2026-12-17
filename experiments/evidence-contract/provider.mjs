// Loopback provider fixtures. No credentials or traffic to a real vendor.
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'

async function serve(handle, exercise) {
  const server = createServer(async (req, res) => {
    try {
      const [code, data] = await handle(req)
      res.writeHead(code, { 'content-type': 'application/json' })
      res.end(JSON.stringify(data))
    } catch {
      res.writeHead(500).end()
    }
  })
  server.listen(0, '127.0.0.1')
  try {
    await once(server, 'listening')
    const base = 'http://127.0.0.1:' + server.address().port
    return await exercise((path, opts) => {
      assert(/^\/[a-z0-9/]+$/.test(path))
      return fetch(base + path, { signal: AbortSignal.timeout(5000), redirect: 'error', ...opts })
    })
  } finally {
    server.close()
    server.closeAllConnections()
  }
}

const address = ['tenant', 'repo', 'root', 'vendor', 'account', 'coverage']

async function collect(request, revision, inventory) {
  const seen = new Set()
  const values = {}
  let cursor = '/first'
  while (cursor !== null) {
    assert(!seen.has(cursor) && seen.size < inventory.length, 'cursor loop')
    seen.add(cursor)
    let response = await request(cursor)
    if (response.status === 429) {
      await response.body.cancel()
      response = await request(cursor)
    }
    const page = await response.json()
    assert.equal(response.status, 200, 'provider unavailable')
    assert.equal(page.account, address[4], 'wrong account')
    assert.equal(page.revision, revision, 'inconsistent window')
    assert(inventory.includes(page.id) && !Object.hasOwn(values, page.id), 'unexpected item')
    values[page.id] = page.value
    cursor = page.next
  }
  assert.equal(Object.keys(values).length, inventory.length, 'incomplete inventory')
  return values
}

// Synthetic response shapes, each with one interrupted read followed by recovery.
// Every adapter must distinguish a failed read from a legitimate value of zero.
const services = {
  artifacts: {
    check: 'expired workflow attempt discarded',
    failed: [410, { attempt: 1 }], ready: { attempt: 2, score: 78 },
    read: run => {
      assert.equal(run.attempt, 2)
      return run.score
    },
  },
  pipelines: {
    check: 'missing child blocked the pipeline',
    failed: [200, { children: { api: 100 } }], ready: { children: { api: 100, web: 0 } },
    read: ({ children }) => {
      assert.deepEqual(Object.keys(children).sort(), ['api', 'web'])
      return Math.min(...Object.values(children))
    },
  },
  analysis: {
    check: 'queued analysis waited for completion',
    failed: [202, { state: 'queued' }], ready: { state: 'finished', coverage: 82 },
    read: job => {
      assert.equal(job.state, 'finished')
      return job.coverage
    },
  },
  uploads: {
    check: 'partial coverage never finalized',
    failed: [200, { parts: [[18, 20]] }], ready: { parts: [[18, 20], [4, 5]] },
    read: ({ parts }) => {
      assert.equal(parts.length, 2)
      const [covered, total] = parts.reduce(([a, b], [c, d]) => [a + c, b + d])
      return Math.round(100 * covered / total)
    },
  },
  findings: {
    check: 'missing finding required explicit resolution',
    failed: [200, { open: [], resolved: [] }], ready: { open: [], resolved: ['issue'] },
    read: ({ open, resolved }) => {
      assert.deepEqual([...open, ...resolved], ['issue'])
      return open.length ? 0 : 100
    },
  },
  tickets: {
    check: 'stale ticket edit rejected',
    failed: [200, { revision: 1, done: true }], ready: { revision: 2, done: false },
    read: ticket => {
      assert.equal(ticket.revision, 2)
      return ticket.done ? 100 : 0
    },
  },
  metrics: {
    check: 'window remained open until late samples arrived',
    failed: [200, { watermark: 9, values: [100] }], ready: { watermark: 10, values: [100, 40] },
    read: ({ watermark, values }) => {
      assert(watermark >= 10)
      return values.reduce((a, b) => a + b) / values.length
    },
  },
}

async function aggregate(request) {
  const entries = []
  for (const [name, service] of Object.entries(services)) {
    const read = async () => {
      const response = await request('/service/' + name)
      const data = await response.json()
      if (response.status >= 500) throw Error('provider fixture error')
      assert.equal(response.status, 200)
      return service.read(data)
    }
    await assert.rejects(read(), assert.AssertionError)
    entries.push([name, await read()])
  }
  const values = Object.fromEntries(entries)
  assert.deepEqual(values, {
    artifacts: 78, pipelines: 0, analysis: 82, uploads: 88, findings: 100, tickets: 0, metrics: 70,
  })
  return values
}

export async function polling(t, db) {
  const inventory = ['api', 'web']
  let revision = 1
  let fault = 'quota'
  let requests = 0
  const pending = new Set(Object.keys(services))
  t.authorize(db, address, 'vendor')
  return serve(req => {
    if (req.url.startsWith('/service/')) {
      const name = req.url.slice('/service/'.length)
      if (!Object.hasOwn(services, name)) return [404, {}]
      return pending.delete(name) ? services[name].failed : [200, services[name].ready]
    }
    if (++requests === 1 && fault === 'quota') return [429, {}]
    if (req.url === '/first') return [200, {
      account: 'account', revision, id: 'api', value: t.value, next: fault === 'early' ? null : '/second',
    }]
    if (fault === 'down') return [503, {}]
    return [200, {
      account: fault === 'foreign' ? 'other' : 'account', revision: fault === 'lag' ? revision - 1 : revision,
      id: fault === 'repeat' ? 'api' : 'web', value: revision, next: fault === 'loop' ? '/first' : null,
    }]
  }, async request => {
    const sync = async () => {
      const rows = await collect(request, revision, inventory)
      // The second aggregation extends the initial inventory after all providers recover.
      if (revision === 2) Object.assign(rows, await aggregate(request))
      t.publish(db, t.run(rows, 'vendor'), revision, { scope: address, subject: 'window-' + revision })
    }
    await sync()
    assert.equal(requests, 3)
    revision++
    for (const [inject, reason] of [
      ['down', /unavailable/], ['early', /incomplete/], ['lag', /window/],
      ['foreign', /account/], ['loop', /cursor/], ['repeat', /item/],
    ]) {
      fault = inject
      await assert.rejects(sync(), reason)
      assert.deepEqual(db.view(address), { api: t.value, web: 1 })
      assert.equal(db.history(address).length, 1)
    }
    fault = null
    await sync()
    assert.deepEqual(db.view(address), {
      api: t.value, web: 2, artifacts: 78, pipelines: 0, analysis: 82,
      uploads: 88, findings: 100, tickets: 0, metrics: 70,
    })
    return ['Rate limit retried', 'Interrupted and inconsistent pages retained the prior inventory',
      'Complete refresh advanced the source window',
      ...Object.entries(services).map(([name, service]) => name + ' — ' + service.check)]
  })
}

export async function webhooks(t, db) {
  t.authorize(db, address, 'vendor', ['upsert'])
  const events = [1, 2, 3].map(n => {
    const run = t.run({ api: n }, 'vendor')
    const plan = t.plan([run], n, { scope: address, mode: 'upsert' })
    return { plan, body: JSON.stringify(t.sign(plan, [run])) }
  })
  // The server looks up the expected plan locally. Only signed packets cross the wire.
  return serve(async req => {
    if (req.method !== 'POST' || !/^\/[1-3]$/.test(req.url)) return [404, {}]
    const { plan } = events[Number(req.url.slice(1)) - 1]
    const chunks = []
    let size = 0
    for await (const chunk of req) {
      size += chunk.length
      if (size > 4096) return [413, {}]
      chunks.push(chunk)
    }
    const packets = JSON.parse(Buffer.concat(chunks))
    try {
      return [200, t.deliver(db, plan, packets)]
    } catch (error) {
      if (error.message.includes('unexpected generation')) return [409, 'gap']
      throw error
    }
  }, async request => {
    const post = async n => {
      const response = await request('/' + n, { method: 'POST', body: events[n - 1].body })
      return [response.status, await response.json()]
    }
    assert.deepEqual(await post(1), [200, 'accepted'])
    assert.deepEqual(await post(1), [200, 'retry'])
    assert.deepEqual(await post(3), [409, 'gap'])
    assert.deepEqual(db.view(address), { api: 1 })
    for (const n of [2, 3]) assert.deepEqual(await post(n), [200, 'accepted'])
    assert.deepEqual(db.view(address), { api: 3 })
    return ['Duplicate acknowledged', 'Missing event blocked advancement', 'Backfill restored order']
  })
}
