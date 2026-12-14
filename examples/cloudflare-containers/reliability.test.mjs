import assert from "node:assert/strict";
import test from "node:test";
import monitor from "./production-monitor/worker.mjs";
import { handoff, serving } from "./policy.mjs";
import { initialRead, predecessor } from "./reliability.mjs";

const active = "8bfb7dfbf3bd";
const staged = "b7d665056080";
const revision = "797f23260cbe7b31b0f66e10e905fb09aea90178";
const report = { snapshot: "62201." + active, viewerMethod: "guest" };
const now = Date.UTC(2026, 11, 14);
const approval = [revision, active, staged].join(":");

test("a live read cannot approve the change it observes", async () => {
  const input = { report, staged, revision, now };
  assert.equal(handoff({ ...input, staged: active }), null);
  for (const change of [{ approval: undefined }, { revision: "4".repeat(40) },
    { staged: "a".repeat(12) }, { report: { ...report, snapshot: "88.123456123456" } },
    { report: { snapshot: report.snapshot } }, { report: { ...report, snapshot: "garbage" } }]) {
    assert.throws(() => handoff({ ...input, approval, ...change }));
  }
  let attempts = 0;
  const cold = async () => ++attempts < 3 ? new Response("", { status: 503 }) : Response.json(report);
  assert.deepEqual(await serving(cold, async () => {}), report);
  await assert.rejects(serving(async () => new Response("", { status: 503 }), async () => {}), /unavailable/);
});

test("only the approved launch receives a predecessor, and an expired transfer grants nothing", async () => {
  const transfer = handoff({ report, staged, revision, approval, now });
  const values = new Map();
  const storage = { transaction: async use => use({ get: key => values.get(key), put: (key, val) => values.set(key, val) }) };
  assert.deepEqual(await predecessor(transfer, storage, now + 1800000), {});
  assert.deepEqual(await predecessor(transfer, storage, now), { SEIKIKA_REPLACES_POLICY: active });
  assert.deepEqual(await predecessor(transfer, storage, now), {});
  assert.deepEqual(await predecessor(null, storage, now), {});
  await assert.rejects(predecessor(approval, storage, now), /Invalid/);
});

test("three cold snapshot responses become one successful guest read", async () => {
  const delays = [];
  const req = new Request("https://example.test/v1/views/home?public_catalog=true");
  const response = await initialRead(req, async request => {
    assert.equal(request.url, req.url);
    return delays.length === 3 ? Response.json(report)
      : Response.json({ code: "snapshot-not-ready" }, { status: 503 });
  }, ms => delays.push(ms));
  assert.deepEqual(await response.json(), report);
  assert.deepEqual(delays, [250, 500, 1000]);
});

test("bounded retries never mask other problems or replay writes", async () => {
  for (const [method, route, code, expected] of [
    ["GET", "views/home", "snapshot-not-ready", 6],
    ["GET", "views/home", "authz-unavailable", 1],
    ["POST", "views/home", "snapshot-not-ready", 1],
    ["GET", "actions", "snapshot-not-ready", 1],
  ]) {
    let calls = 0;
    const req = new Request("https://example.test/v1/" + route, { method });
    const response = await initialRead(req, async () => {
      calls++;
      return Response.json({ code }, { status: 503 });
    }, async () => {});
    assert.equal(calls, expected);
    assert.equal(response.status, 503);
    assert.deepEqual(await response.json(), { code });
  }
});

test("the 20-minute readiness cadence requires explicit opt-in", async t => {
  const ready = t.mock.fn(async () => Response.json({ ready: true }));
  const primary = value => [{ role: "primary", pod: "db1", value }];
  t.mock.method(globalThis, "fetch", async () => Response.json({ metrics: [
    { metric: "planetscale_postgres_connection_state", values: primary(1) },
    { metric: "planetscale_postgres_settings_max_connections", values: primary(10) },
  ] }));
  const env = { PORTAL: { fetch: ready } };
  const tick = minute => monitor.scheduled({ cron: "*/5 * * * *", scheduledTime: Date.UTC(2026, 11, 14, 0, minute) }, env);
  await tick(0);
  assert.equal(ready.mock.callCount(), 0);
  env.SEIKIKA_KEEP_WARM = "true";
  await tick(5);
  await tick(20);
  assert.equal(ready.mock.callCount(), 1);
});
