import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("two consumers keep the same failure and reject a missing receipt", (t) => {
  const root = mkdtempSync(join(tmpdir(), "seikika-replay-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const dir = join(root, "inputs");
  const pin = execFileSync(process.execPath, [join(import.meta.dirname, "publish.mjs"), dir],
    { encoding: "utf8" }).trim();
  assert.match(pin, /^[a-f0-9]{64}$/);
  const env = {
    ...process.env,
    SEIKIKA_EVIDENCE_PLAN: join(dir, "plan.json"),
    SEIKIKA_EVIDENCE_SHA256: pin,
    SEIKIKA_EVIDENCE_TRACE: "1",
  };
  const args = ["report", join(import.meta.dirname, "portal"), "--skip", "seikika,seikika-assessments"];
  const run = (...flags) => spawnSync("seikika", [...args, ...flags], { env, encoding: "utf8" });
  function read(...flags) {
    const result = run(...flags);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stderr, /"outcome":"reused"/);
    const report = JSON.parse(result.stdout);
    assert.equal(report.evidence.planSha256, pin);
    return report.scores;
  }
  const scores = read("-o", "json");
  assert.deepEqual(read("--tree"), scores);
  assert.equal(scores.quality["crate:api"].rules.covered, "pass");
  assert.equal(scores.quality["crate:worker"].rules.covered, "fail");

  renameSync(join(dir, "worker.json"), join(dir, "held.json"));
  const missing = run("-o", "json");
  assert.equal(missing.status, 2, missing.stderr);
  assert.match(missing.stderr, /worker\.json/);
  assert.equal(missing.stdout, "");
});
