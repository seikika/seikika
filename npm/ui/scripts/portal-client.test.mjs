import assert from "node:assert/strict";
import test from "node:test";
import { expectSession, portalClient } from "../src/api.ts";

globalThis.location = { search: "" };
globalThis.document = { cookie: "" };
globalThis.localStorage = { getItem: () => null, setItem() {} };

/** Answer each request with the next of `answers`, a status and a problem code. */
function portal(...answers) {
  const asked = [];
  globalThis.fetch = async (path, init) => {
    asked.push(init.method ?? "GET");
    const [status, code] = answers[Math.min(asked.length, answers.length) - 1];
    return new Response(JSON.stringify({ code }), { status });
  };
  return asked;
}

test("a read waits while a changed configuration takes over", async () => {
  const asked = portal([503, "snapshot-not-ready"], [200, "read"]);
  assert.equal((await portalClient()("/v1/views/home")).body.code, "read");
  assert.equal(asked.length, 2);
});

test("a change and any other failure are not sent again", async () => {
  let asked = portal([503, "snapshot-not-ready"]);
  assert.equal((await portalClient()("/v1/runs", { method: "POST" })).status, 503);
  assert.equal(asked.length, 1);
  asked = portal([503, "authz-unavailable"]);
  assert.equal((await portalClient()("/v1/views/home")).status, 503);
  assert.equal(asked.length, 1);
});

test("a page that is left stops waiting", async () => {
  const asked = portal([503, "snapshot-not-ready"], [200, "read"]);
  const left = new AbortController();
  const answer = portalClient()("/v1/views/home", { signal: left.signal });
  setTimeout(() => left.abort(), 20);
  const started = performance.now();
  await answer;
  assert.ok(performance.now() - started < 400);
  assert.ok(asked.length <= 2);
});

test("a page of another session sends nothing and loads again", async () => {
  const asked = portal([200, "read"]);
  let loads = 0;
  globalThis.location = { search: "", reload: () => { loads++; } };
  globalThis.document = { cookie: "seikika-csrf=bob" };
  expectSession(true);
  assert.equal((await portalClient()("/v1/runs", { method: "POST" })).status, 200);
  globalThis.document = { cookie: "seikika-csrf=cat" };
  const never = portalClient()("/v1/runs", { method: "POST" });
  assert.equal(await Promise.race([never, new Promise(ok => setTimeout(ok, 50, "nothing"))]), "nothing");
  assert.deepEqual([asked.length, loads], [1, 1]);
  expectSession(false);
});
