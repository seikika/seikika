import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("SDK documentation rejects punctuation but accepts non-English prose", t => {
  const root = mkdtempSync(join(tmpdir(), "sdk-comments-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "scripts"));
  symlinkSync(new URL("../npm", import.meta.url), join(root, "npm"), "dir");
  const checker = join(root, "scripts/sdk-docs.mjs");
  writeFileSync(join(root, "pnpm-workspace.yaml"), "packages: ['.']\n");
  copyFileSync(new URL("./sdk-docs.mjs", import.meta.url), checker);
  writeFileSync(join(root, "package.json"), JSON.stringify({
    name: "sample", exports: { ".": "./api.ts" },
  }));
  writeFileSync(join(root, "README.md"), "# Sample\n### `sample`\nReturns labels.\n");
  writeFileSync(join(root, "api.ts"), `
    /** ... */
    export const placeholder = 0;
    /** ラベルを返す */
    export const label = 1;
  `);
  const output = execFileSync(process.execPath, [checker, "--npm"], { encoding: "utf8" });
  const { data } = JSON.parse(output);
  assert.deepEqual(data.undocumented, ["sample placeholder"]);
  assert.deepEqual(data.referenceGaps, []);
});
