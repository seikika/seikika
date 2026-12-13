import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { decisionFor, decisionGroups, readDecision } = await import("../src/lib/verification.ts");
const fixture = new URL("../../../integrations/portal/fixtures/decisions.ndjson", import.meta.url);
const rows = readFileSync(fixture, "utf8").trim().split("\n").map(line => JSON.parse(line).data.verification);
const snapshot = entries => ({
  catalog: { example: entries.map(f => f.subject) },
  entities: Object.fromEntries(entries.map(fields => [fields.subject, { fields }])),
});

test("the portal retains uncertainty and counts only the subjects in scope", () => {
  const data = snapshot(rows);
  assert.equal(decisionFor(data, "pending").label, "Unknown");
  assert.equal(decisionFor(data, "guide").label, "Exempt");
  assert.equal(decisionFor(data, "itoa").observed[0], "11 passed");
  assert.equal(decisionFor(data, "click").label, "Pass");
  assert.deepEqual(decisionGroups(data, "example").map(g => g.counts),
    [{ pass: 1, fail: 1, unknown: 1, not_applicable: 1 }]);
  const [exempt] = decisionGroups(snapshot(rows.filter(r => !r.applies)), "example");
  assert.equal(exempt.counts.pass + exempt.counts.fail + exempt.counts.unknown, 0);
});

test("unrelated fields, incomplete projections and public catalogs do not imply verification", () => {
  for (const bad of [{ projection: "" }, { decision: "constructor" }, { edition: "" }, { rosterDigest: "wrong" }]) {
    assert.equal(readDecision({ ...rows[0], ...bad }), undefined);
  }
  assert.deepEqual(decisionGroups({ ...snapshot(rows), publicCatalog: true }, "example"), []);
  assert.deepEqual(decisionGroups(snapshot([...rows, { subject: "other" }]), "example"), []);
});

test("distinct clauses, approved editions and rosters never share a denominator", () => {
  for (const key of ["clauseId", "edition", "rosterDigest"]) {
    const data = snapshot(rows.map((r, i) => i ? r : { ...r, [key]: "a".repeat(64) }));
    assert.equal(decisionGroups(data, "example").length, 2);
  }
});
