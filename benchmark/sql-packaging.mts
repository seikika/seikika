// Node 24. Run on an idle Linux x86-64 host from the repository root.
import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";

const bins = process.argv.slice(2).map(p => resolve(p));
assert.equal(bins.length, 4, "Pass published 0.22.0, lite, standard and complete executables");
const input = bins.map(path => ({
  bytes: statSync(path).size,
  sha256: createHash("sha256").update(readFileSync(path)).digest("hex"),
}));
assert.equal(input[0].sha256, "1bb7fa1dfc283c229d06b7d4bdaf29045d9161bddb0600d9b4b62cfcf6d2ff62");
assert.equal(new Set(input.map(x => x.sha256)).size, 4);
const variants = ["v022", "lite", "standard", "complete", "completeDataFusion"];
const work = mkdtempSync(join(tmpdir(), "sql-packaging-"));
const capture = join(work, "baseline.json");
const probe = ["sql", "--budget", "0", "--standard", "probe",
  "SELECT 'checkout' AS subject, 1 AS passed"];
const portal = "examples/reference-portal";

const batch = join(work, "batch.json");
const queries = [
  "SELECT count(*) AS n FROM catalog.entities",
  "SELECT owner FROM catalog.services WHERE id='repository:payments-api'",
  "SELECT outcome FROM standards.assessments WHERE standard='github-app-hygiene' AND subject='repository:payments-api'",
  "SELECT count(*) AS n FROM catalog.relations",
];
const rows = [[{ n: 21 }], [{ owner: "group:payments" }], [{ outcome: "pass" }], [{ n: 4 }]];
const local = ["sql", "--portal", portal, "--budget", "0"];
const together = [...local, "--batch", batch];

function environment(i: number) {
  const env = { ...process.env };
  delete env.SEIKIKA_SQL_ENGINE;
  if (i === 4) env.SEIKIKA_SQL_ENGINE = "datafusion";
  return env;
}

function invoke(i: number, args: string[]) {
  const env = environment(i);
  const start = process.hrtime.bigint();
  const child = spawnSync(bins[Math.min(i, 3)], args, { encoding: "utf8", timeout: 30000, env });
  const us = Number((process.hrtime.bigint() - start) / 1000n);
  assert.equal(child.status, 0, child.stderr);
  return { us, output: child.stdout };
}

function inventory(i: number) {
  return invoke(i, ["describe"]).output.trim().split("\n").map(row => JSON.parse(row));
}

function contracts() {
  const before = inventory(0);
  const commands = before.filter(r => r.kind === "command");
  const tools = before.filter(r => r.kind === "mcp-tool");
  assert.ok(commands.length && tools.length);
  for (const i of [2, 3]) {
    const after = inventory(i);
    for (const old of before) {
      const entry = after.find(r => r.externalId === old.externalId);
      assert.ok(entry, old.externalId);
      if (old.kind === "command") {
        for (const arg of old.data.args) assert.deepEqual(
          entry.data.args.find((a: { name: string }) => a.name === arg.name), arg, old.externalId);
        for (const key of entry.data.undocumentedArgs) assert.ok(old.data.undocumentedArgs.includes(key));
      } else {
        assert.deepEqual(entry.data.inputSchema, old.data.inputSchema);
      }
    }
  }
  return { commands: commands.length, tools: tools.length,
    arguments: commands.reduce((total, cmd) => total + cmd.data.args.length, 0) };
}

function sample(i: number, args: string[]): { us: number, result: unknown } {
  if (args[0] === "separate") {
    const parts = queries.map(q => sample(i, [...local, q]));
    return { us: parts.reduce((sum, part) => sum + part.us, 0), result: parts.map(p => p.result) };
  }
  const { us, output } = invoke(i, args);
  if (args[0] === "--version") {
    assert.match(output, /^seikika \d+\.\d+\.\d+/);
    return { us, result: true };
  }
  const doc = JSON.parse(output);
  if (args[0] === "report") {
    assert.ok(doc.fixtures && doc.scores);
    return { us, result: doc.scores };
  }
  if (args[0] === "validate") {
    assert.ok(doc.ok);
    return { us, result: doc };
  }
  if (args[1] === "--tables") {
    assert.ok(doc["workspace.files"] && doc["catalog.services"]);
    return { us, result: doc };
  }
  if (i) assert.equal(doc.engine, i === 4 ? "datafusion" : "sqlite");
  assert.equal(doc.http_reads, 0);
  assert.equal(doc.offline, args[1] === "--replay");
  assert.equal(doc.ok, true);
  assert.equal(doc.incomplete, false);
  if (args[1] === "--portal") {
    if (args.includes("--batch")) {
      assert.deepEqual(doc.results, rows);
      return { us, result: doc.results };
    }
    assert.deepEqual(doc.rows, rows[queries.indexOf(args.at(-1)!)]);
    return { us, result: doc.rows };
  }
  assert.deepEqual(doc.rows, [{ subject: "checkout", passed: 1, standard: "probe", outcome: "pass" }]);
  return { us, result: doc.rows };
}

// Reject a large, consistent loss. Isolated pauses on shared CI hosts
// and tiny absolute changes in a process launch should not block releases.
function sustained(base: number[], candidate: number[]) {
  const losses = candidate.filter((t, i) => t > Math.max(base[i] * 1.2, base[i] + 2000));
  return losses.length * 4 >= base.length * 3;
}

const control = Array(48).fill(10000);
assert.ok(sustained(control, Array(48).fill(13000)));
assert.ok(!sustained(control, control.map((v, i) => i < 35 ? 50000 : v)));
assert.ok(!sustained(Array(48).fill(1000), Array(48).fill(2999)));

// A window compares the p95 of 100 validated calls with the baseline
// in the same round. Require both a relative and an absolute loss.
function loadRegression(base: number[], candidate: number[]) {
  assert.equal(base.length, 8);
  assert.equal(candidate.length, base.length);
  assert.ok([...base, ...candidate].every(t => Number.isSafeInteger(t) && t > 0));
  const losses = candidate.filter((t, i) =>
    (t - base[i]) * 10 > base[i] && t - base[i] > 2000).length;
  return { losses, regressed: losses >= 6 };
}

const reference = Array(8).fill(50000);
assert.ok(loadRegression(reference, reference.map((v, i) => i < 6 ? 55001 : v)).regressed);
assert.ok(!loadRegression(reference, reference.map((v, i) => i < 5 ? 75000 : v)).regressed);
assert.ok(!loadRegression(reference, Array(8).fill(55000)).regressed);
assert.ok(!loadRegression(Array(8).fill(5000), Array(8).fill(7000)).regressed);
assert.throws(() => loadRegression(reference, []));
assert.throws(() => loadRegression(reference, Array(8).fill(0)));

function trial(command: string[], ids: number[]) {
  const times = ids.map(() => [] as number[]);
  const expected = sample(0, command).result;
  for (const i of ids.slice(1)) assert.deepEqual(sample(i, command).result, expected);
  for (let r = 0; r < 48; ++r) {
    for (let j = 0; j < ids.length; ++j) {
      const k = (r + j) % ids.length;
      const { us, result } = sample(ids[k], command);
      assert.deepEqual(result, expected);
      times[k].push(us);
    }
  }
  const medians = times.map(series => {
    const sorted = [...series].sort((a, b) => a - b);
    return (sorted[23] + sorted[24]) / 2;
  });
  return { variants: ids.map(i => variants[i]), medians_us: medians, samples_us: times };
}

function checkSerial(command: string, report: ReturnType<typeof trial>) {
  const { variants, samples_us, medians_us } = report;
  for (let k = 1; k < variants.length; ++k) {
    assert.ok(!sustained(samples_us[0], samples_us[k]), JSON.stringify({
      command, slower: variants[k], medians_us, paired_us: [samples_us[0], samples_us[k]],
    }));
  }
}

assert.throws(() => checkSerial("control", {
  variants: ["baseline", "slow"], medians_us: [10000, 13000],
  samples_us: [control, Array(48).fill(13000)],
}), /slow/);

// Enforce rejection as well as agreement on successful queries. A prior
// release is a reference for compatibility, not an oracle for false passes.
function decisions(i: number) {
  let tested = 0;
  function run(args: string[], expected: number) {
    const result = spawnSync(bins[Math.min(i, 3)], ["sql", "--budget", "0", ...args],
      { encoding: "utf8", timeout: 30000, env: environment(i) });
    assert.equal(result.status, expected, `${variants[i]}: ${args.join(" ")}: ${result.stderr}`);
    tested++;
    if (expected === 2) {
      assert.ok(result.stderr.trim());
      assert.equal(result.stdout.trim(), "");
      return;
    }
    const doc = JSON.parse(result.stdout);
    assert.equal(doc.engine, i === 4 ? "datafusion" : "sqlite");
    assert.equal(doc.ok, expected === 0);
    return doc.rows;
  }
  const gate = ["--standard", "probe"];
  run([...gate, "SELECT 'prod' AS subject, count(*) < '1' AS passed"], 1);
  run([...gate, "SELECT 'prod' AS subject, json_extract('{\"n\":10}','n') < 5 AS passed"], 1);
  run([...gate, "SELECT 'prod' AS subject, json_extract('{\"n\":\"invalid\"}','n') > 0 AS passed"], 2);
  run([...gate, "SELECT 'prod' AS subject, coalesce(NULL,'10') > 5 AS passed"], 0);
  run(["--portal", portal, ...gate,
    "SELECT id AS subject, coalesce(tier, '0') > 0 OR owner IS NOT NULL AS passed FROM catalog.services WHERE lifecycle='production'"], 1);
  for (const predicate of ["FALSE", "1=0"]) {
    const query = `SELECT 'all' AS subject, count(*)=0 AND NOT EXISTS (SELECT 1 FROM federation.assessments WHERE level='none') AS passed WHERE ${predicate}`;
    const plan = JSON.parse(invoke(i, ["sql", "--explain", query]).output);
    assert.deepEqual(plan.missing_grants, ["--child", "--scorecard"]);
    run([...gate, query], 2);
  }
  for (const count of ["unknown", "0oops", "99999999999999999999999", "0", "2"]) {
    run([...gate, `WITH counts AS (SELECT 'repo' AS id, '${count}' AS critical) SELECT id AS subject, CASE WHEN CAST(critical AS INTEGER)=0 THEN 1 ELSE 0 END AS passed FROM counts`],
      count === "0" ? 0 : count === "2" ? 1 : 2);
  }
  for (const zero of ["0", "'0'"]) {
    const result = run(["--portal", portal, ...gate,
      `SELECT id AS subject, tier > ${zero} OR owner IS NOT NULL AS passed FROM catalog.services WHERE lifecycle='production' ORDER BY id`], 1);
    assert.equal(result[1].subject, "repository:ledger");
    assert.equal(result[1].outcome, "fail");
  }
  const source = join(work, "typed.json");
  for (const n of [15, 1]) {
    writeFileSync(source, JSON.stringify({ command: ["printf", "%s", JSON.stringify([{ id: "a", n }])],
      columns: { id: "text", n: "integer" } }));
    run(["--source", "t=" + source, ...gate, "SELECT id AS subject, n < '5' AS passed FROM byo.t"], n === 15 ? 1 : 0);
  }
  const file = join(work, variants[i] + "-failed.json");
  const verdicts = run(["--portal", portal, "--source", "deployments=examples/sql-standards/deployments.json",
    "--checks", "examples/sql-standards/production.yaml", "--capture", file], 1);
  assert.equal(verdicts.length, 6);
  const audit = run(["--from", file, ...gate,
    "SELECT 'all' AS subject, count(*)=0 AS passed, count(*) AS failures FROM evidence.results WHERE standard='production-readiness' AND result->>'outcome'<>'pass'"], 1);
  assert.equal(audit[0].failures, 2);
  assert.deepEqual(run(["--from", file, "SELECT count(*) AS n FROM evidence.results WHERE standard=result->>'standard'"], 0), [{ n: 6 }]);
  return tested;
}

// The elapsed metric excludes spawn and process exit.

async function load(i: number) {
  const launch = promisify(execFile);
  const env = environment(i);
  const times: number[] = [];
  const start = performance.now();
  async function worker() {
    for (let n = 0; n < 25; ++n) {
      const { stdout, stderr } = await launch(bins[Math.min(i, 3)], [...together, "--metrics"],
        { timeout: 30000, env, encoding: "utf8" });
      const doc = JSON.parse(stdout), m = JSON.parse(stderr);
      assert.ok(doc.ok && !doc.incomplete && !doc.offline && doc.http_reads === 0);
      if (i) assert.equal(doc.engine, i === 4 ? "datafusion" : "sqlite");
      assert.deepEqual(doc.results, rows);
      assert.ok(m.event === "seikika.sql.v1" && m.queries === 4 && m.status === "ok" && m.http_reads === 0);
      assert.ok(Number.isSafeInteger(m.elapsed_us) && m.elapsed_us > 0);
      times.push(m.elapsed_us);
    }
  }
  await Promise.all(Array.from({ length: 4 }, worker));
  const totalWallMs = Math.round(performance.now() - start);
  const sorted = times.toSorted((a, b) => a - b);
  assert.equal(times.length, 100);
  return { workers: 4, successful: times.length, totalWallMs,
    medianUs: (sorted[49] + sorted[50]) / 2, p95Us: sorted[94], elapsedUs: times };
}

try {
  writeFileSync(batch, JSON.stringify(queries));
  invoke(0, [...probe, "--capture", capture]);
  const sql = [0, 1, 2, 3, 4];
  const dx = contracts();
  const negativeControls = Object.fromEntries([2, 3, 4].map(i => [variants[i], decisions(i)]));
  const results = {
    separate: trial(["separate"], [0, 2, 3, 4]),
    batch: trial(together, [0, 2, 3, 4]),
    version: trial(["--version"], [0, 1, 2, 3]),
    tables: trial(["sql", "--tables"], sql),
    firstQuery: trial(probe, sql),
    replay: trial(["sql", "--replay", capture], sql),
    validate: trial(["validate", "--format", "json", portal], [0, 2, 3]),
    report: trial(["report", "--fixtures", portal, "-o", "json"], [0, 2, 3]),
  };
  // Rotate first position across every window. Keep the first sample and
  // the unrounded timings, including any window that trips the release gate.
  const ids = [0, 2, 3, 4];
  const windows: Record<string, Awaited<ReturnType<typeof load>>[]> = {};
  for (const i of ids) windows[variants[i]] = [];
  for (let round = 0; round < 8; round++) {
    for (let position = 0; position < ids.length; position++) {
      const i = ids[(position + round) % ids.length];
      windows[variants[i]].push(await load(i));
    }
  }
  const pressure = Object.fromEntries(Object.entries(windows).map(([name, samples]) => {
    const values = samples.flatMap(w => w.elapsedUs).sort((a, b) => a - b);
    const p95Us = values[Math.ceil(values.length * 0.95) - 1];
    const p95ByWindow = samples.map(s => s.p95Us);
    const comparison = loadRegression(windows.v022.map(s => s.p95Us), p95ByWindow);
    return [name, { workers: 4, successful: values.length, p95Us, ...comparison,
      medianUs: (values[values.length / 2 - 1] + values[values.length / 2]) / 2,
      totalWallMs: samples.reduce((sum, s) => sum + s.totalWallMs, 0),
      p95ByWindow, elapsedUs: samples.flatMap(s => s.elapsedUs) }];
  }));
  console.log(JSON.stringify({
    variants: variants.slice(0, 4), input,
    host: { os: process.platform, arch: process.arch, node: process.version },
    dx, negativeControls, results, pressure,
  }, null, 2));
  // Retain every sample before either timing gate can reject the run.
  for (const [command, report] of Object.entries(results)) checkSerial(command, report);
  for (const [variant, report] of Object.entries(pressure)) {
    assert.ok(!report.regressed, `${variant}: concurrent p95 regression in ${report.losses}/8 windows`);
  }
} finally {
  rmSync(work, { recursive: true });
}
