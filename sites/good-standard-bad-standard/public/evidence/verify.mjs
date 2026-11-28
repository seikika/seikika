// Recount a published catalog and replay the archived Lighthouse measurements.
// Node.js 22+, standard library only. All inputs are local files.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";

const [catalogPath, manifestPath] = process.argv.slice(2);
if (!catalogPath || !manifestPath)
  throw new Error("Usage: node verify.mjs catalog.json lab-captures.json");
const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const catalog = read(catalogPath);
assert.equal(
  catalog.rubric.version,
  1,
  "This verifier supports rubric version 1",
);
const dimensions = catalog.rubric.dimensions.map((dimension) => dimension.id);
assert.equal(new Set(dimensions).size, 8);
assert.equal(dimensions.length, 8);
assert.ok(catalog.standards.length > 0);
let verified = 0;
for (const entry of catalog.standards) {
  const counts = { verified: 0, contrary: 0, unknown: 0 };
  for (const id of dimensions) {
    const fact = entry.evidence?.[id];
    const status = fact?.status ?? "unknown";
    assert.ok(Object.hasOwn(counts, status), entry.id + "/" + id);
    counts[status]++;
    const rule = entry.score.rules.find((rule) => rule.id === id);
    assert.equal(rule.status, status, entry.id + "/" + id);
    if (fact) {
      assert.equal(rule.source, fact.source);
      assert.equal(rule.reviewedOn, fact.reviewedOn);
    }
  }
  for (const [key, value] of Object.entries({
    passed: counts.verified,
    unknown: counts.unknown,
    contrary: counts.contrary,
    total: dimensions.length,
  })) {
    assert.equal(entry.score[key], value, entry.id + "/" + key);
  }
  verified += counts.verified;
}
console.log(
  `${catalog.standards.length} practices, ${verified} verified findings.`,
);
const manifest = read(manifestPath);
assert.ok(manifest.captures.length > 0);
for (const capture of manifest.captures) {
  const bytes = gunzipSync(
    readFileSync(join(dirname(manifestPath), capture.archive)),
  );
  assert.equal(
    createHash("sha256").update(bytes).digest("hex"),
    capture.rawReportSha256,
  );
  const report = JSON.parse(bytes);
  assert.equal(report.finalDisplayedUrl, capture.page);
  assert.equal(report.fetchTime, capture.observedAt);
  assert.equal(report.lighthouseVersion, capture.version);
  const scores = Object.fromEntries(
    Object.entries(report.categories).map(([id, category]) => {
      assert.equal(typeof category.score, "number", id);
      return [id, Math.round(category.score * 100)];
    }),
  );
  assert.deepEqual(scores, capture.scoreOutOf100);
  console.log(capture.page, scores);
}
