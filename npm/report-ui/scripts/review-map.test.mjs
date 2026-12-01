import { test } from "node:test";
import assert from "node:assert/strict";
import { reviewMapProblems } from "./review-map.mjs";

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
