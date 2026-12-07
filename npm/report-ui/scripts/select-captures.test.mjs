import assert from "node:assert/strict";
import test from "node:test";
import { selectCaptures } from "./select-captures.mjs";

const captures = [["github", "portal", "id"], ["tokei", "portal", "id"], ["scim", "portal", "id"]];

test("no arguments select every capture", () => {
  assert.deepEqual(selectCaptures(captures, []), captures);
});

test("named slugs select only those captures, in the script's order", () => {
  assert.deepEqual(selectCaptures(captures, ["scim", "github"]).map(([slug]) => slug), ["github", "scim"]);
});

test("an unknown slug is an error that lists the known ones", () => {
  assert.throws(() => selectCaptures(captures, ["gitlab"]), /No capture named gitlab\. Known: github, tokei, scim/);
});
