import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("a green Node exit alone cannot certify a release test file", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "release-cases-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const reporter = "require-cases.mjs";
  copyFileSync(join(import.meta.dirname, reporter), join(cwd, reporter));
  const env = { ...process.env };
  delete env.NODE_TEST_CONTEXT;
  const host = "dist-host.test.ts";
  const run = (...files: string[]) =>
    spawnSync(process.execPath, ["--test", "--test-reporter=./" + reporter, host, ...files],
              { cwd, env, encoding: "utf8" });
  const good = 'import test from "node:test"; test("works", () => {});';
  writeFileSync(join(cwd, "good.test.ts"), good);
  const other = join(cwd, "other.test.ts");
  writeFileSync(other, good);
  writeFileSync(join(cwd, host), good);
  const incomplete = run("good.test.ts", "other.test.ts");
  assert.equal(incomplete.status, 1);
  assert.match(incomplete.stdout, /release-host-recovery/);
  const recovery = "wait for a new draft, resume interrupted and rate-limited uploads, publish once";
  writeFileSync(join(cwd, host), good.replace("works", recovery));
  assert.equal(run("good.test.ts", "other.test.ts").status, 0);
  assert.equal(run("good.test.ts").status, 1);
  mkdirSync(join(cwd, "sibling"));
  writeFileSync(join(cwd, "sibling", "other.test.ts"), good);
  assert.equal(run("good.test.ts", "sibling/other.test.ts").status, 1);
  for (const source of ["", good + 'test.skip("missing");', good + 'test.todo("later");']) {
    writeFileSync(other, source);
    const result = run("good.test.ts", "other.test.ts");
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stdout, /other\.test\.ts/);
  }
});
