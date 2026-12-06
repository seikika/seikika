import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { effectScope, nextTick, ref } from "vue";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { usePortalRequest } = await vite.ssrLoadModule("/npm/ui/src/requests.ts");

const publicReport = { status: 200, body: { viewerMethod: "guest" }, snapshot: "1.public", etag: '"public"' };
const privateReport = { status: 200, body: { viewer: "fixture-user" }, snapshot: "1.private", etag: '"private"' };
const response = (status) => ({ status, body: null, snapshot: null });

function fixture(t, responses) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const scope = effectScope();
  t.after(() => scope.stop());
  const audience = ref("initial");
  const calls = [];
  const request = scope.run(() => usePortalRequest(() => "/report", {
    request: async (path, init) => {
      calls.push({ path, etag: new Headers(init.headers).get("if-none-match") });
      return responses.shift();
    },
    scope: () => audience.value,
    revalidate: true,
    retryUnavailable: true,
    retainOnUnavailable: (result) => result.body?.viewerMethod === "guest",
  }));
  return { ...request, audience, calls };
}

test("an unchanged guest report keeps the same snapshot object", async (t) => {
  const { result, reload, calls, unavailable } = fixture(t, [publicReport, response(304)]);
  await nextTick();
  assert.equal(result.value, publicReport);
  reload();
  await nextTick();
  assert.equal(calls[1].etag, publicReport.etag);
  assert.equal(result.value, publicReport);
  assert.equal(unavailable.value, false);
});

test("a guest gateway failure keeps public data, then access refusal clears it", async (t) => {
  const denied = response(403);
  const { result, reload, calls, unavailable } = fixture(t, [publicReport, response(503), denied]);
  await nextTick();
  reload();
  await nextTick();
  assert.equal(result.value, publicReport);
  assert.equal(unavailable.value, true);
  reload();
  await nextTick();
  assert.equal(calls[2].etag, publicReport.etag);
  assert.equal(result.value, denied);
  assert.equal(unavailable.value, false);
});

test("the signed-in retry fetches the body without the discarded report's ETag", async (t) => {
  const failed = response(503);
  const { result, reload, calls, unavailable } = fixture(t, [privateReport, failed, privateReport]);
  await nextTick();
  reload();
  await nextTick();
  assert.equal(calls[1].etag, privateReport.etag);
  assert.equal(result.value, failed);
  assert.equal(unavailable.value, false);
  t.mock.timers.tick(999);
  assert.equal(calls.length, 2);
  t.mock.timers.tick(1);
  await nextTick();
  assert.equal(calls[2].etag, null);
  assert.equal(result.value, privateReport);
});

test("switching audience discards the previous snapshot and its validator", async (t) => {
  const { audience, result, calls } = fixture(t, [publicReport, privateReport]);
  await nextTick();
  audience.value = "signed-in";
  await nextTick();
  assert.equal(calls[1].etag, null);
  assert.equal(result.value, privateReport);
});
