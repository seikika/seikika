// Independent compatibility check for the local reference-portal servers used by probe.mjs.
import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";

const [before, after] = process.argv.slice(2);
assert(before && after && before !== after);
const entity = "/entities/repository:payments-api";
const paths = [
  "/me", "/snapshot", "/entities", "/entities?q=repo&limit=2&fields=title,ownership",
  "/entities?include=relations&kind=Repository", "/entities?filter=bad(",
  "/entities?include=wrong", "/entities?min_snapshot=bad", entity, entity + "?fields=id,title",
  entity + "/scorecards", entity + "/view", entity + "/graph?direction=in",
  entity + "/explain?field=ownership", entity + "/history", "/entities/unknown",
  "/views/home", "/views/entity/repository:payments-api", "/scorecards", "/scorecards/ownership",
  "/scorecards/ownership?rule=has-owner&outcome=fail", "/scorecards/ownership/history?days=30",
  "/scorecards/missing", "/views/scorecard/ownership", "/campaigns", "/campaigns/missing",
  "/campaigns/missing/history", "/views/campaign/missing", "/collections", "/collections/missing",
  "/actions?entity=repository:payments-api", "/actions",
  "/actions/install-approved-app/options/app?entity=repository:payments-api", "/runs", "/runs/missing",
  "/notifications", "/notifications?unread=true&limit=10", "/notifications/settings",
  "/notifications/unread", "/rebellion", "/rebellion/missing/history", "/views/report?partial=true",
  "/views/report?children=summary", "/views/report?children=bad", "/views/report/children/unknown",
  "/ops/derived", "/views/ops", "/connectors",
];

async function get(origin, path, user, etag) {
  const headers = { "x-seikika-user": user };
  if (etag) headers["If-None-Match"] = etag;
  const r = await fetch(origin + "/v1" + path, { headers });
  const body = await r.text();
  return {
    status: r.status, json: body ? JSON.parse(body) : null,
    etag: r.headers.get("etag"), snapshot: r.headers.get("x-seikika-snapshot"),
  };
}

// These describe the serving process or its clock. Keep their presence and type under test.
function volatile(path, json) {
  if (path === "/snapshot" || path === "/views/ops") return [json, "recompute_ms"];
  if (path === "/connectors") return [json.control, "instance"];
  if (path.startsWith("/views/report?")) return [json.publication, "epoch"];
  return [];
}

const users = ["dave", "alice", "erin"];
const results = [];
for (const user of users) {
  for (const path of paths) {
    const key = user + " " + path;
    const [a, b] = await Promise.all([get(before, path, user), get(after, path, user)]);
    assert.equal(b.status, a.status, key);
    assert(b.status < 500, key);
    if (a.snapshot) assert.equal(b.snapshot, a.snapshot, key);
    if (a.etag) {
      assert(b.etag, key);
      const cached = await get(after, path, user, b.etag);
      assert.equal(cached.status, 304, key);
      assert.equal(cached.json, null, key);
      assert.equal(cached.etag, b.etag, key);
    }
    let difference;
    if (!isDeepStrictEqual(a.json, b.json)) {
      const [old, field] = volatile(path, a.json);
      const [next] = volatile(path, b.json);
      if (old && next && Object.hasOwn(old, field) && Object.hasOwn(next, field)) {
        assert.equal(typeof old[field], typeof next[field], key);
        difference = field;
        next[field] = old[field];
      }
      assert.deepEqual(b.json, a.json, key);
    }
    results.push({ user, path, status: a.status, difference, revalidated: Boolean(a.etag) });
  }
}
console.log(JSON.stringify({
  comparisons: results.length, identical: results.filter(r => !r.difference).length,
  revalidated: results.filter(r => r.revalidated).length, results,
}, null, 2));
