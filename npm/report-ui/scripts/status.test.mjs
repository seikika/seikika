import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { isFailing, isHidden, isPassing } = await import("../src/lib/status.ts");

// The fault these guard against: a scorecard served to a reader who may not see another team's rule
// results. Upstream redaction keeps such an entity's level but drops its `rules`. The tallies must
// treat it as hidden (unknown), never as a silent pass — otherwise "1 of 22 fail" understates the
// real count and an entity row reads "0 of 0 pass".

test("a scored entity with no rule outcomes is hidden, not passing", () => {
  const redacted = { level: "silver" }; // level kept, rules withheld from this reader
  assert.equal(isHidden(redacted), true);
  // It is neither a pass nor a fail: its outcomes are simply unknown to the reader.
  assert.equal(isPassing(redacted.rules), false);
});

test("an entity whose outcomes are visible is not hidden", () => {
  assert.equal(isHidden({ level: "gold", rules: { runbook: "pass" } }), false);
  assert.equal(isHidden({ level: "none", rules: { runbook: "fail" } }), false);
  // An empty-but-present rules map still means the reader sees the (zero) outcomes.
  assert.equal(isHidden({ level: "bronze", rules: {} }), false);
});

test("a skipped (out-of-scope) entity is not counted as hidden", () => {
  assert.equal(isHidden({ level: "skipped" }), false);
  assert.equal(isHidden({ level: "skipped", rules: {} }), false);
});

test("a missing score is not hidden", () => {
  assert.equal(isHidden(undefined), false);
  assert.equal(isHidden(null), false);
});

test("isFailing still ignores unknown and skipped", () => {
  assert.equal(isFailing("fail"), true);
  assert.equal(isFailing("pass"), false);
  assert.equal(isFailing("unknown"), false);
  assert.equal(isFailing("skipped"), false);
});
