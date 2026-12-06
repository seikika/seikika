import { test } from "node:test";
import assert from "node:assert/strict";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { install } from "./transaction.ts";

test("restore replaced files and consumed intents after a late rename failure", (t) => {
  const root = mkdtempSync(join(tmpdir(), "rollback-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const [manifest, log, first, last] = ["manifest", "log", "first", "last"].map(
    (f) => join(root, f),
  );
  for (const f of [manifest, first, last]) writeFileSync(f, "original");
  const edits = new Map([
    [manifest, "next"],
    [log, "new"],
  ]);
  assert.throws(
    () =>
      install(root, edits, [first, last], (source, dest) => {
        if (source === last) throw Error("injected failure");
        renameSync(source, dest);
      }),
    /injected failure/,
  );
  for (const f of [manifest, first, last])
    assert.equal(readFileSync(f, "utf8"), "original");
  assert.equal(existsSync(log), false);
});
