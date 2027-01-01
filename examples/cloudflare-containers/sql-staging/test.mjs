// Run explicitly against an authorized staging URL. Keep the token out of argv.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

const origin = new URL(process.env.STAGE_URL);
assert.equal(origin.protocol, "https:");
assert.equal(origin.href, origin.origin + "/");
const token = process.env.SQL_STAGE_TOKEN;
assert(/^[0-9a-f]{64}$/.test(token));
const scope = process.env.SCOPE;
assert(["reader", "all"].includes(scope));
const digest = process.env.EXPECTED_SHA256;
assert(/^[0-9a-f]{64}$/.test(digest));

async function request(path, status = 200, bearer = token, method = "GET") {
  const response = await fetch(new URL(path, origin), {
    method, redirect: "error", signal: AbortSignal.timeout(60_000),
    headers: bearer ? {authorization: "Bearer " + bearer} : {},
  });
  assert.equal(response.status, status, path + " returned " + response.status);
  assert.match(response.headers.get("cache-control") ?? "", /no-store/);
  if (status === 200) return response.json();
  assert.equal(await response.text(), "");
}

test("deny missing and invalid grants and refuse extra inputs", async () => {
  await request("/v1/checks", 401, null);
  await request("/v1/checks", 401, "0".repeat(64));
  await request("/v1/checks?sql=select", 404);
  await request("/v1/checks", 404, token, "POST");
  await request("/readyz", 404);
});

const expected = {
  "repository:checkout-web": "none",
  "repository:payments-api": "bronze",
};
if (scope === "all") Object.assign(expected, {
  "repository:ledger": "bronze",
  "repository:legacy-tool": "skipped",
  "repository:platform-infra": "bronze",
});

function check(doc) {
  assert.equal(doc.sha256, digest);
  assert.equal(doc.scope, scope);
  assert.equal(doc.migration, true);
  assert.equal(doc.metric.event, "seikika.sql.v1");
  assert.equal(doc.metric.status, "ok");
  assert.equal(doc.metric.queries, 6);
  assert.equal(doc.metric.http_reads, 0);
  assert.equal(doc.metric.output_rows, 30);
  assert(doc.snapshot.startsWith(digest + "-" + scope + "-"));
}

test("release migration, restricted fields, subject set and levels", async t => {
  const start = performance.now();
  const doc = await request("/v1/checks");
  check(doc);
  const first = performance.now() - start;
  t.diagnostic(JSON.stringify({first_ms: Math.round(first), peak_bytes: doc.memory_peak,
    limit_bytes: doc.memory_limit}));
  assert(first < 45_000);
  const page = await request("/v1/entities?limit=200");
  const scores = await request("/v1/scorecards/github-app-hygiene");
  assert.equal(page.next_cursor, null);
  assert.equal(page.snapshot, doc.snapshot);
  assert.equal(scores.snapshot, doc.snapshot);
  assert.equal(page.items.length, scope === "all" ? 21 : 2);
  assert.equal(new Set(page.items.map(e => e.id)).size, page.items.length);
  for (const item of page.items) assert.deepEqual(item.fields, {});
  assert.deepEqual(page.items.filter(e => e.kind === "Repository").map(e => e.id).sort(),
    Object.keys(expected).sort());
  assert.equal(scores.count, Object.keys(expected).length);
  assert.equal(scores.entities.length, scores.count);
  assert.deepEqual(Object.fromEntries(scores.entities.map(e => [e.id, e.level])), expected);
  assert.deepEqual(scores.by_level, scope === "all" ? {none: 1, bronze: 3, skipped: 1}
    : {none: 1, bronze: 1});
});

test("100 warm checks with two callers", {skip: process.env.LOAD !== "1"}, async t => {
  const samples = [];
  let peak = 0;
  async function caller() {
    for (let i = 0; i < 50; i++) {
      const start = performance.now();
      const doc = await request("/v1/checks");
      check(doc);
      samples.push(Math.round(performance.now() - start));
      peak = Math.max(peak, doc.memory_peak ?? 0);
    }
  }
  await Promise.all([caller(), caller()]);
  samples.sort((a, b) => a - b);
  t.diagnostic(JSON.stringify({requests: samples.length, p50_ms: samples[49],
    p95_ms: samples[94], max_ms: samples[99], peak_bytes: peak || null}));
  assert(samples[49] < 2000 && samples[94] < 5000);
  assert(peak > 0 && peak < 768 * 1024 * 1024, "missing or excessive cgroup peak");
});

test("two children, offline replay and denied reader", {skip: process.env.FEDERATE !== "1"}, t => {
  assert.equal(scope, "all");
  const reader = new URL(process.env.READER_URL);
  assert.equal(reader.protocol, "https:");
  assert.equal(reader.href, reader.origin + "/");
  assert(reader.origin !== origin.origin);
  const grant = process.env.SQL_READER_TOKEN;
  assert(/^[0-9a-f]{64}$/.test(grant) && grant !== token);
  const dir = mkdtempSync(join(tmpdir(), "sql-federation-"));
  t.after(() => rmSync(dir, {recursive: true, force: true}));
  const capture = join(dir, "federated.json");
  const args = ["--child", "stage=" + origin.origin, "--child", "reader=" + reader.origin,
    "--scorecard", "github-app-hygiene", "--budget", "4",
    "SELECT e.portal,e.snapshot,e.id,a.level FROM federation.entities e " +
    "JOIN federation.assessments a ON e.portal=a.portal AND e.snapshot=a.snapshot " +
    "AND e.id=a.subject ORDER BY e.portal,e.id"];
  const env = {};
  for (const k of ["PATH", "HTTPS_PROXY", "https_proxy", "NO_PROXY", "SSL_CERT_FILE"]) {
    if (process.env[k]) env[k] = process.env[k];
  }
  function sql(options, creds = {}) {
    const result = spawnSync(process.env.SEIKIKA_BIN, ["sql", "--metrics", ...options],
      {env: {...env, ...creds}, encoding: "utf8", timeout: 100_000});
    assert(!result.error);
    for (const value of [token, grant]) {
      assert(!result.stderr.includes(value) && !result.stdout.includes(value));
    }
    return result;
  }
  const good = {SEIKIKA_SQL_STAGE_TOKEN: token, SEIKIKA_SQL_READER_TOKEN: grant};
  const live = sql(["--capture", capture, ...args], good);
  assert.equal(live.status, 0);
  const doc = JSON.parse(live.stdout);
  assert.equal(doc.http_reads, 4);
  assert.equal(doc.incomplete, false);
  assert.equal(doc.rows.length, 7);
  for (const name of ["stage", "reader"]) {
    const rows = doc.rows.filter(row => row.portal === name);
    const view = name === "stage" ? "all" : "reader";
    assert.equal(new Set(rows.map(row => row.snapshot)).size, 1);
    assert(rows[0].snapshot.startsWith(digest + "-" + view + "-"));
    const ids = name === "stage" ? Object.keys(expected).sort()
      : ["repository:checkout-web", "repository:payments-api"];
    assert.deepEqual(rows.map(row => row.id), ids);
    for (const row of rows) assert.equal(row.level, expected[row.id]);
  }
  const replay = sql(["--replay", capture, "--budget", "0"]);
  assert.equal(replay.status, 0);
  const saved = JSON.parse(replay.stdout);
  assert(saved.offline && saved.http_reads === 0);
  assert.deepEqual(saved.rows, doc.rows);
  const denied = sql(args, {...good, SEIKIKA_SQL_READER_TOKEN: token});
  assert.equal(denied.status, 2);
  assert.equal(denied.stdout, "");
  assert(denied.stderr.includes("401"));
});
