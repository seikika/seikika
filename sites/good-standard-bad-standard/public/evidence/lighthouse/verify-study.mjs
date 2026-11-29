// Regrade recorded agent outputs without model credentials. Run beside the other study files.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  closeSync,
  mkdtempSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const study = JSON.parse(
  readFileSync(new URL("agent-study.json", import.meta.url)),
);
const grader = fileURLToPath(new URL("agent-trial.mjs", import.meta.url));
const skill = fileURLToPath(new URL("agent-study-skill.md", import.meta.url));
const sha256 = (file) =>
  createHash("sha256").update(readFileSync(file)).digest("hex");
assert.equal(sha256(grader), study.graderSha256);
assert.equal(sha256(skill), study.skillSha256);
const work = mkdtempSync(join(tmpdir(), "lighthouse-study-"));
try {
  const fixture = join(work, "fixture");
  const setup = spawnSync(process.execPath, [grader, "prepare", fixture], {
    stdio: "inherit",
  });
  assert.equal(setup.status, 0, "The archived fixture must regenerate.");
  for (const [path, expected] of Object.entries(study.inputFileSha256)) {
    assert.equal(sha256(join(fixture, path)), expected, path);
  }
  for (const { model, runs } of study.cohorts) {
    const groups = new Map();
    assert.equal(new Set(runs.map((run) => run.runId)).size, runs.length);
    for (const run of runs) {
      let passed = false;
      if (run.result !== null) {
        writeFileSync(join(work, "RESULT.json"), JSON.stringify(run.result));
        const log = join(work, "grader.log");
        const fd = openSync(log, "w");
        let replay;
        try {
          replay = spawnSync(process.execPath, [grader, "grade", work], {
            stdio: ["ignore", fd, "inherit"],
          });
        } finally {
          closeSync(fd);
        }
        if (replay.error) throw replay.error;
        const checks = Object.fromEntries(
          readFileSync(log, "utf8")
            .trim()
            .split("\n")
            .map((line) => {
              const [outcome, key] = line.split(" ");
              return [key, outcome === "PASS"];
            }),
        );
        assert.deepEqual(checks, run.checks, run.runId);
        passed = replay.status === 0;
      }
      assert.equal(passed, run.passed, run.runId);
      const label = run.harness + " / " + run.arm;
      const counts = groups.get(label) ?? { passed: 0, attempts: 0 };
      counts.passed += Number(passed);
      counts.attempts++;
      groups.set(label, counts);
    }
    assert.equal(groups.size, 4);
    for (const [label, { passed, attempts }] of groups) {
      assert.equal(attempts, study.repetitionsPerArmPerHarness, label);
      console.log(model, label, passed + "/" + attempts);
    }
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
