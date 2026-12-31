// Start each release CLI with SEIKIKA_CONNECTORS=off, separate SEIKIKA_STATE_DIR,
// and OpenFGA on PATH. Use serve examples/reference-portal --fixtures --listen 127.0.0.1:PORT.
// node experiments/graphql/probe.mjs http://127.0.0.1:3196 http://127.0.0.1:3197
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { isDeepStrictEqual as equal } from "node:util";

const [before, after] = process.argv.slice(2);
const id = "repository:payments-api";
const view = "/views/entity/" + id;
const variables = { id, rated: true };
const query = JSON.stringify({ operationName: "EntityTools", variables });

function matches(expected, actual, requests, bytes, previous) {
  return equal(actual, expected) && requests === 1 && bytes < previous;
}

if (before === "controls") {
  const expected = { actions: [{ allowed: false }], assigned: true };
  console.log(JSON.stringify({
    complete: matches(expected, structuredClone(expected), 1, 60, 120),
    wrongPermission: matches(expected, { ...expected, actions: [{ allowed: true }] }, 1, 60, 120),
    omitted: matches(expected, {}, 1, 2, 120),
    extraRequest: matches(expected, expected, 2, 60, 120),
    larger: matches(expected, expected, 1, 121, 120),
    benchmarkSha256: createHash("sha256").update(readFileSync(import.meta.filename)).digest("hex"),
  }, null, 2));
  process.exit(0);
}

assert(before && after && before !== after);
async function get(origin, path, body) {
  const response = await fetch(origin + "/v1" + path, {
    method: body ? "POST" : "GET", body,
    headers: { "x-seikika-user": "dave", "content-type": "application/json" },
  });
  const bytes = Buffer.from(await response.arrayBuffer());
  if (response.status !== 200) assert.fail(path + " " + bytes.toString().slice(0, 180));
  return bytes;
}

function project(page, decisions) {
  assert.equal(page.entity.id, id);
  assert(page.actions.length && page.freshness.length && page.fixes.ownership);
  return {
    snapshot: page.snapshot, actions: page.actions, refreshable: page.refreshable, freshness: page.freshness,
    restricted: Object.fromEntries(Object.entries(page.scorecards)
      .filter(([, score]) => score.level?.redacted).map(([name, score]) => [name, score.level])),
    assigned: decisions.assignments.some(a => a.binding.scope === id),
  };
}

const snapshots = new Map();
async function sample(origin, path) {
  const start = performance.now();
  const bodies = path ? [await get(origin, path)] : origin === before
    ? await Promise.all([get(origin, view), get(origin, "/rebellion")])
    : [await get(origin, "/graphql", query)];
  const ms = performance.now() - start;
  const [first, second] = bodies.map(b => JSON.parse(b));
  assert(!first.errors);
  const value = path ? first : second ? project(first, second) : first.data.entity;
  if (!path && !second) assert.deepEqual(first, { data: { entity: value } });
  assert.equal(typeof value.snapshot, "string");
  assert(value.snapshot.length);
  if (!snapshots.has(origin)) snapshots.set(origin, value.snapshot);
  assert.equal(value.snapshot, snapshots.get(origin));
  return { ms, value: { ...value, snapshot: null }, requests: bodies.length, bytes: bodies.reduce((n, b) => n + b.length, 0) };
}

function stats(samples) {
  const ms = samples.map(s => s.ms).sort((a, b) => a - b);
  return { p50: ms[50], p95: ms[95], bytes: samples[0].bytes, requests: samples[0].requests, ms: samples.map(s => s.ms) };
}

for (const path of [null, view, "/entities/" + id, "/entities?limit=50", "/entities/" + id + "/graph", "/views/home", "/scorecards", "/scorecards/ownership"]) {
  const a = [], b = [];
  for (let i = -5; i < 101; i++) {
    const results = new Map();
    for (const origin of i % 2 ? [before, after] : [after, before]) results.set(origin, await sample(origin, path));
    const old = results.get(before), next = results.get(after);
    assert.deepEqual(next.value, old.value, path ?? "tools");
    if (!path) assert(matches(old.value, next.value, next.requests, next.bytes, old.bytes));
    if (i >= 0) { a.push(old); b.push(next); }
  }
  console.log(JSON.stringify({ path: path ?? "tools", before: stats(a), after: stats(b), requestBodyBytes: path ? 0 : Buffer.byteLength(query) }));
}
