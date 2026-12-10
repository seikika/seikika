import assert from "node:assert/strict";
import test from "node:test";
import { aliasLevels, ownLevel } from "../src/lib/levels.ts";

// Language is a standard; one standard with its own level names rates it, and a meta-standard on
// the language profile rates it too, on the standard ladder.
const D = {
  kinds: { Language: { role: "standard" } },
  scorecards: {
    review: { kind: "Language", role: "standard", levels: ["reviewed", "checklisted", "standardized"] },
    profile: { kind: "Language", role: "meta", levels: ["bronze"] },
    idle: { kind: "Language", role: "standard", levels: ["bronze"] },
  },
  scores: {
    review: { "language:rust": { level: "standardized" }, "language:sql": { level: "checklisted" } },
    profile: { "language:rust": { level: "bronze" } },
    idle: { "language:rust": { level: "skipped" }, "language:sql": { level: "skipped" } },
  },
};
aliasLevels(D);

test("the only standard that rates a kind names its levels, past a meta-standard and a card that skips them all", () => {
  assert.equal(ownLevel(D, "Language", "gold"), "standardized");
  assert.equal(ownLevel(D, "Language", "silver", "review"), "checklisted");
});

test("a level read from the other side's scorecard keeps its own name", () => {
  assert.equal(ownLevel(D, "Language", "bronze", "profile"), "bronze");
});
