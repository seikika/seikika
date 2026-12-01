import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  mkdtempSync,
  mkdirSync,
  rmSync,
  writeFileSync,
  symlinkSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { compareOutputs, outputDigest } from "./output-digests.ts";

test("writer accepts only exact-SHA measurements with the entire declared inventory", (t) => {
  const root = mkdtempSync(join(tmpdir(), "output-evidence-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  execFileSync("git", ["init", "-q"], { cwd: root });
  execFileSync(
    "git",
    [
      "-c",
      "user.name=Test",
      "-c",
      "user.email=test@example.invalid",
      "commit",
      "--allow-empty",
      "-qm",
      "seed",
    ],
    { cwd: root },
  );
  const source = execFileSync("git", ["rev-parse", "HEAD"], {
    cwd: root,
    encoding: "utf8",
  }).trim();
  mkdirSync(join(root, ".changeset"));
  const old = "a".repeat(64);
  writeFileSync(
    join(root, ".changeset/output-digests.json"),
    JSON.stringify({ a: old }),
  );
  const outputs = { a: "dist" },
    digests = { a: "b".repeat(64) };
  assert.deepEqual(
    compareOutputs(root, outputs, JSON.stringify({ source, digests })).changed,
    ["a"],
  );
  for (const bad of [
    { source: "HEAD", digests },
    { source, digests: {} },
    { source, digests: { a: ".", b: old } },
    { source, digests: { a: "x" } },
  ])
    assert.throws(
      () => compareOutputs(root, outputs, JSON.stringify(bad)),
      /source or inventory|invalid measured/,
    );
  mkdirSync(join(root, "dist"));
  assert.throws(() => outputDigest(root, "dist"), /empty/);
  symlinkSync(
    join(root, ".changeset/output-digests.json"),
    join(root, "dist", "escape"),
  );
  assert.throws(
    () => outputDigest(root, "dist"),
    /unexpected built output type/,
  );
});
