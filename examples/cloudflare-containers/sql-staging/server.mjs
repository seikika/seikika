// The Docker image contains only public fixtures. Every query and argument
// comes from this file. No route accepts SQL, provider settings or credentials.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

const scope = process.env.SCOPE;
assert(["all", "reader"].includes(scope));
const visible = new Set(["repository:payments-api", "repository:checkout-web"]);
const binary = "/usr/local/bin/seikika";
const card = "github-app-hygiene";
const run = promisify(execFile);
const digest = createHash("sha256");
for await (const chunk of createReadStream(binary)) digest.update(chunk);
const sha256 = digest.digest("hex");
const temp = await mkdtemp(join(tmpdir(), "sql-stage-"));
const batch = join(temp, "batch.json");
await writeFile(batch, JSON.stringify([
  "SELECT count(*) AS n FROM catalog.entities",
  "SELECT owner FROM catalog.services WHERE id='repository:payments-api'",
  "SELECT outcome FROM standards.assessments WHERE standard='github-app-hygiene' AND subject='repository:payments-api'",
  "SELECT count(*) AS n FROM catalog.relations",
  "SELECT id, kind, snapshot FROM catalog.entities ORDER BY id",
  "SELECT subject, level, rule, outcome FROM standards.assessments WHERE standard='github-app-hygiene' ORDER BY subject, rule",
]));

async function execute(args) {
  const {stdout, stderr} = await run(binary, [
    "sql", "--budget", "0", "--timeout", "10", "--metrics", ...args,
  ], {env: {}, maxBuffer: 256 * 1024, timeout: 15_000, killSignal: "SIGKILL"});
  const doc = JSON.parse(stdout);
  const metric = JSON.parse(stderr);
  assert(doc.ok && !doc.incomplete && doc.http_reads === 0);
  assert(metric.event === "seikika.sql.v1" && metric.status === "ok" && metric.http_reads === 0);
  return {doc, metric};
}

async function migration() {
  const dir = await mkdtemp(join(temp, "migration-"));
  try {
    const output = join(dir, "new.json");
    const {doc} = await execute(["--migrate", "sqlite-v1.json", "--capture", output,
      "SELECT 'repository:payments-api' AS subject, coalesce(NULL,1) AS passed"]);
    const replay = await execute(["--replay", output]);
    assert(doc.offline && replay.doc.offline);
    assert.deepEqual(replay.doc.rows, doc.rows);
    assert.equal(doc.rows[0].outcome, "pass");
  } finally {
    await rm(dir, {recursive: true, force: true});
  }
}

async function memory(file) {
  const value = await readFile("/sys/fs/cgroup/" + file, "utf8").catch(() => "");
  return /^\d+$/.test(value.trim()) ? Number(value) : null;
}

async function query(route) {
  const {doc, metric} = await execute(["--portal", "portal", "--batch", batch]);
  assert.deepEqual(doc.results.slice(0, 4), [
    [{n: 21}], [{owner: "group:payments"}], [{outcome: "pass"}], [{n: 4}],
  ]);
  const [, , , , items, scores] = doc.results;
  assert.equal(items.length, 21);
  assert.equal(new Set(items.map(item => item.id)).size, 21);
  assert.equal(scores.length, 5);
  assert.equal(new Set(scores.map(item => item.subject)).size, 5);
  const version = items[0].snapshot;
  assert(version && items.every(item => item.snapshot === version));
  const fingerprint = createHash("sha256").update(JSON.stringify([items, scores])).digest("hex");
  const snapshot = [sha256, scope, fingerprint].join("-");
  const allowed = id => scope === "all" || visible.has(id);
  if (route === "/v1/entities?limit=200") {
    return {snapshot, items: items.filter(item => allowed(item.id)).map(({id, kind}) => ({id, kind, fields: {}})), next_cursor: null};
  }
  if (route === "/v1/scorecards/" + card) {
    const by_level = Object.create(null);
    const entities = scores.filter(row => allowed(row.subject)).map(({subject, level, outcome, rule}) => {
      assert(items.some(item => item.id === subject));
      assert(outcome === "pass" || outcome === "fail" || (level === "skipped" && outcome === null));
      by_level[level] = (by_level[level] ?? 0) + 1;
      return {id: subject, level, failing: outcome === "fail" ? {[rule]: outcome} : {}};
    });
    return {scorecard: card, snapshot, count: entities.length, entities, by_level};
  }
  await migration();
  return {sha256, fixture: "acme", snapshot, scope, metric, migration: true,
    memory_limit: await memory("memory.max"), memory_peak: await memory("memory.peak")};
}

let active = 0;
const routes = new Set(["/v1/checks", "/v1/entities?limit=200", "/v1/scorecards/" + card]);
const server = createServer(async (req, res) => {
  if (req.method === "GET" && req.url === "/readyz") return res.writeHead(204).end();
  if (req.method !== "GET" || !routes.has(req.url)) return res.writeHead(404).end();
  if (active >= 2) return res.writeHead(503).end();
  active++;
  const start = performance.now();
  try {
    const data = await query(req.url);
    res.writeHead(200, {"content-type": "application/json"}).end(JSON.stringify(data));
  } catch {
    res.writeHead(503).end();
  } finally {
    active--;
    console.log(JSON.stringify({event: "sql.stage", status: res.statusCode,
      elapsed_ms: Math.round(performance.now() - start)}));
  }
});
server.listen(8080, "0.0.0.0");
