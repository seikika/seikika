import assert from "node:assert/strict";
import { test } from "node:test";
import { support } from "./support.mjs";

test("a template counts once, at the level of its import, unless its result differs", () => {
  const imported = [
    { id: "a", status: "unchanged" }, { id: "b", status: "edit" }, { id: "c", status: "unchanged" },
    { id: "d", status: "unchanged", minimal: ["the form refuses an answer"] }, { id: "e", status: "unsupported" },
  ];
  const one = (id, repo, verdict = "same", backstage = "ok") => ({ id, repo, verdict, backstage });
  const { templates, repositories, levels } = support(imported, [
    one("a", "x"), one("a", "x"), one("b", "x"), one("c", "y"), one("c", "y", "different"),
    one("d", "z"), one("e", "z"), one("a2", "z", "same", "failed"),
  ]);
  assert.deepEqual([templates, repositories], [5, 3]);
  assert.deepEqual(Object.fromEntries(Object.entries(levels).map(([k, v]) => [k, v.templates])), {
    unchanged: 1, edit: 1, unsupported: 2, different: 1,
  });
  assert.equal(levels.unchanged.repositoryWeighted.toFixed(3), "0.167");
});
