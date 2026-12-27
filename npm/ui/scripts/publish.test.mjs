import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { publish } from "./publish.mjs";

async function build(root, name, files) {
  for (const [file, text] of Object.entries(files)) {
    await mkdir(join(root, name, file, ".."), { recursive: true });
    await writeFile(join(root, name, file), text);
  }
}

test("a build replaces the last one, and the same build leaves its files alone", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "publish-"));
  t.after(() => rm(root, { recursive: true }));
  const [built, target] = [join(root, "dist"), join(root, "ui-dist")];

  await build(root, "dist", { "index.html": "one", "assets/a.js": "a" });
  assert.equal(await publish(built, target), true, "the first build has nothing to replace");
  const before = await stat(join(target, "index.html"));

  await build(root, "dist", { "index.html": "one", "assets/a.js": "a" });
  assert.equal(await publish(built, target), false);
  const after = await stat(join(target, "index.html"));
  assert.deepEqual([after.ino, after.mtimeMs], [before.ino, before.mtimeMs]);

  await build(root, "dist", { "index.html": "one", "assets/b.js": "a" });
  assert.equal(await publish(built, target), true, "a renamed asset is a change");
  assert.deepEqual(await readdir(join(target, "assets")), ["b.js"]);
  assert.equal(await readFile(join(target, "index.html"), "utf8"), "one");
  assert.deepEqual(await readdir(root), ["ui-dist"]);
});
