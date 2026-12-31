import assert from "node:assert/strict";
import test from "node:test";
import { batchPortalReads } from "../src/graphql-batch.ts";

const operation = (operationName, variables = {}) => JSON.stringify({ operationName, variables });
const request = (client, name, signal, variables) => client("/v1/graphql", {
  method: "POST", body: operation(name, variables), signal,
});
const ok = body => ({ status: 200, body, snapshot: "4.abc" });

function recordingClient(calls) {
  return batchPortalReads(async (path, init) => {
    const body = JSON.parse(init.body);
    calls.push({ path, body, headers: init.headers });
    const answer = op => ({ data: { name: op.operationName } });
    return ok(Array.isArray(body) ? body.map(answer) : answer(body));
  });
}

test("one render coalesces reads while preserving order, variables, status and snapshot", async () => {
  const client = batchPortalReads(async (path, init) => {
    assert.equal(path, "/v1/graphql");
    assert.equal(init.method, "POST");
    assert.deepEqual(JSON.parse(init.body), [
      { operationName: "EntityHistory", variables: { id: "a" } },
      { operationName: "EntityTools", variables: { id: "b" } },
    ]);
    return ok([{ errors: [{ extensions: { status: 404 } }] }, { data: { entity: { id: "b" } } }]);
  });
  const [history, tools] = await Promise.all([
    request(client, "EntityHistory", undefined, { id: "a" }),
    request(client, "EntityTools", undefined, { id: "b" }),
  ]);
  assert.equal(history.status, 404);
  assert.deepEqual(tools, ok({ data: { entity: { id: "b" } } }));
});

test("singleton requests keep their original shape across clients and render turns", async () => {
  const calls = [];
  const a = recordingClient(calls), b = recordingClient(calls);
  await Promise.all([request(a, "PortalStatus"), request(b, "PortalHome")]);
  await request(a, "PortalUnread");
  assert.deepEqual(calls.map(c => c.body.operationName), ["PortalStatus", "PortalHome", "PortalUnread"]);
});

test("custom headers, writes, interactive reads and ad hoc text bypass batching", async () => {
  const calls = [];
  const api = recordingClient(calls);
  await Promise.all([
    request(api, "PortalStatus"),
    api("/v1/graphql", { method: "POST", headers: { "x-custom": "yes" }, body: operation("PortalHome") }),
    api("/v1/rebellion", { method: "POST", body: "{}" }),
    request(api, "Search"),
    api("/v1/graphql", { method: "POST", body: JSON.stringify({ operationName: "Ownership", query: "{ me }" }) }),
  ]);
  assert.equal(calls.length, 5);
  assert.equal(calls[0].headers["x-custom"], "yes");
  assert(calls.every(c => !Array.isArray(c.body)));
});

test("groups split at five, repeated names and the UTF-8 body limit", async () => {
  const calls = [];
  const api = recordingClient(calls);
  const names = ["EntityTools", "Ownership", "EntityHistory", "PortalStatus", "PortalUnread", "PortalHome"];
  await Promise.all(names.map(n => request(api, n)));
  assert.equal(calls[0].body.length, 5);
  assert.equal(calls[1].body.operationName, "PortalHome");
  await Promise.all([request(api, "Ownership"), request(api, "Ownership")]);
  const variables = { id: "é".repeat(2050) };
  await Promise.all([request(api, "Ownership", null, variables), request(api, "EntityTools", null, variables)]);
  assert.equal(calls.length, 6);
  assert(calls.slice(2).every(c => !Array.isArray(c.body)));
});

test("unmount before flush drops a request without starting the transport", async () => {
  const calls = [];
  const api = recordingClient(calls);
  const controller = new AbortController();
  const read = request(api, "PortalHome", controller.signal);
  controller.abort();
  await assert.rejects(read, { name: "AbortError" });
  assert.deepEqual(calls, []);
});

test("cancelling a member in flight leaves the sibling's response slot intact", async () => {
  const result = Promise.withResolvers();
  let transport;
  const api = batchPortalReads((_, init) => { transport = init.signal; return result.promise; });
  const first = new AbortController();
  const cancelled = request(api, "PortalStatus", first.signal);
  const kept = request(api, "PortalUnread");
  await Promise.resolve();
  first.abort();
  await assert.rejects(cancelled, { name: "AbortError" });
  assert(!transport.aborted);
  result.resolve(ok([{ data: {} }, { data: { unread: 5 } }]));
  assert.deepEqual(await kept, ok({ data: { unread: 5 } }));
});

test("the last cancellation stops a shared fetch", async () => {
  let transport;
  const api = batchPortalReads((_, init) => {
    transport = init.signal;
    return new Promise((_, reject) => transport.addEventListener("abort", () => reject(transport.reason)));
  });
  const a = new AbortController(), b = new AbortController();
  const reads = Promise.allSettled([request(api, "PortalStatus", a.signal), request(api, "PortalHome", b.signal)]);
  await Promise.resolve();
  a.abort();
  assert(!transport.aborted);
  b.abort();
  assert(transport.aborted);
  for (const item of await reads) assert.equal(item.reason.name, "AbortError");
});

test("whole-request failures reach every member and malformed arrays fail closed", async () => {
  const pair = client => Promise.allSettled([request(client, "PortalStatus"), request(client, "PortalUnread")]);
  const refusal = { status: 403, body: { code: "csrf" }, snapshot: null };
  for (const item of await pair(batchPortalReads(async () => refusal))) assert.deepEqual(item.value, refusal);
  for (const send of [async () => ok([]), async () => { throw new Error("offline"); }]) {
    for (const item of await pair(batchPortalReads(send))) assert.equal(item.status, "rejected");
  }
});
