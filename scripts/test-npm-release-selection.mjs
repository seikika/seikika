import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("report-only rehearsal uses the exact public UI even with a UI tarball present", (t) => {
  const root = mkdtempSync(join(tmpdir(), "release-npm-selection-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const script = join(root, "scripts", "check-npm-release.mjs");
  for (const folder of ["bin", "scripts", "packs", "npm/ui-kit", "npm/report-ui"])
    mkdirSync(join(root, folder), { recursive: true });
  copyFileSync(new URL("./check-npm-release.mjs", import.meta.url), script);
  writeFileSync(join(root, "npm/ui-kit/package.json"), JSON.stringify({ version: "0.4.0" }));
  writeFileSync(join(root, "npm/report-ui/package.json"), JSON.stringify({ version: "0.6.0" }));
  const ui = join(root, "packs", "seikika-ui-0.4.0.tgz");
  const report = join(root, "packs", "seikika-astro-report-0.6.0.tgz");
  for (const archive of [ui, report]) writeFileSync(archive, "");
  // Capture the consumer's actual install invocation without a network or npm credential.
  writeFileSync(join(root, "bin", "npm"), '#!/bin/sh\nprintf "%s\\n" "$@" >&2\nexit 17\n', { mode: 0o755 });
  /** @param {...string} selection */
  const run = (...selection) => spawnSync(process.execPath,
    [script, "packed", join(root, "packs"), ...selection], {
      encoding: "utf8",
      env: { ...process.env, PATH: join(root, "bin") + ":" + process.env.PATH },
    });
  const reportOnly = run("astro-report").stderr;
  assert.match(reportOnly, /\n@seikika\/ui@0\.4\.0\n/);
  assert.ok(reportOnly.includes("\n" + report + "\n"));
  assert.ok(!reportOnly.includes("\n" + ui + "\n"));
  const both = run("ui", "astro-report").stderr;
  assert.ok(both.includes("\n" + ui + "\n"));
  assert.ok(both.includes("\n" + report + "\n"));
  assert.doesNotMatch(both, /\n@seikika\/ui@0\.4\.0\n/);
});
