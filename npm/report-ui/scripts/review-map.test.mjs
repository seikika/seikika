import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { reviewMapProblems } from "./review-map.mjs";

const script = fileURLToPath(new URL("./review-map.mjs", import.meta.url));
const journeys = JSON.parse(readFileSync(new URL("../stories/review-map.json", import.meta.url), "utf8"));

function runCli(indexPath) {
  return spawnSync(process.execPath, [script, indexPath], { encoding: "utf8" });
}

const states = ["populated", "empty", "restricted", "unauthenticated", "unavailable", "error"];
const scenarios = states.map(state => ({ id: state, name: state, note: "Context", state }));
const sections = [{ title: "Find a service", purpose: "An owner finds the service", scenarios }];
const index = { entries: Object.fromEntries(states.map(id => [id, { type: "story" }])) };
test("a review map links each declared state to a built story", () => {
  assert.deepEqual(reviewMapProblems(sections, index), []);
  assert.match(reviewMapProblems(sections, { entries: {} }).join(" "), /Story not found/);
  assert.match(reviewMapProblems([{ ...sections[0], scenarios: scenarios.slice(1) }], index).join(" "), /No declared populated/);
  assert.match(reviewMapProblems([{ ...sections[0], scenarios: [...scenarios, scenarios[0]] }], index).join(" "), /Duplicate/);
  assert.match(reviewMapProblems([{ ...sections[0], purpose: "" }], index).join(" "), /reader task/);
  for (const [field, blanks] of [["id", [""]], ["name", ["", "  "]], ["note", ["", "  "]], ["state", ["", "  "]]]) {
    for (const blank of blanks) {
      const incomplete = { ...scenarios[0], [field]: blank };
      assert.match(reviewMapProblems([{ ...sections[0], scenarios: [incomplete, ...scenarios.slice(1)] }], index).join(" "), /missing its story, label, context, or state/, `${field}: ${JSON.stringify(blank)}`);
    }
  }
});

test("a missing Storybook index is reported without a stack trace", () => {
  const missing = join(mkdtempSync(join(tmpdir(), "review-map-")), "index.json");
  const result = runCli(missing);
  assert.equal(result.status, 1);
  assert.match(result.stderr, new RegExp(`Storybook index not found: ${missing}`));
  assert.doesNotMatch(result.stderr, /ENOENT/);
});

test("the review map CLI reports resolved links and missing stories", () => {
  const dir = mkdtempSync(join(tmpdir(), "review-map-"));
  const indexPath = join(dir, "index.json");
  const ids = journeys.flatMap(section => section.scenarios.map(story => story.id));
  writeFileSync(indexPath, JSON.stringify({ entries: Object.fromEntries(ids.map(id => [id, { type: "story" }])) }));
  const ok = runCli(indexPath);
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(ok.stdout, new RegExp(`Review map: ${journeys.length} journeys and ${ids.length} story links resolve`));
  writeFileSync(indexPath, JSON.stringify({ entries: {} }));
  const missing = runCli(indexPath);
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /Story not found in build: hosted-portal--home/);
});
