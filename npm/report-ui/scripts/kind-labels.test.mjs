import assert from "node:assert/strict";
import test from "node:test";
import { kindFieldLabel } from "../src/lib/kind-display.ts";
import { scoredNothing } from "../src/lib/entity-scores.ts";
import { kindTitle } from "../src/lib/kind-title.ts";

const kinds = {
  Language: {
    title: "Language", fields: {},
    namespaces: {
      ocr: { label: "Reviewed by Open Code Review", facts: [{ field: "reviewedFiles", label: "Reviewed files" }] },
      tokei: { label: "Lines, counted by tokei", facts: [{ field: "code", label: "Code lines" }] },
    },
  },
};

test("an extension field reads as its owner labelled the namespace and the fact", () => {
  const D = { kinds };
  assert.equal(kindFieldLabel(D, "Language", "ocr.reviewedFiles"), "Reviewed by Open Code Review: Reviewed files");
  assert.equal(kindFieldLabel(D, "Language", "ocr.code"), "Reviewed by Open Code Review: Code");
  assert.equal(kindFieldLabel(D, "Language", "tokei.code"), "Lines, counted by tokei: Code lines");
  // Without a display for the namespace, or for a plain field, the field's own words stand.
  assert.equal(kindFieldLabel(D, "Language", "ci.coverage"), "Ci coverage");
  assert.equal(kindFieldLabel(D, "Language", "ungovernedFiles"), "Ungoverned files");
});

test("a reserved action describes verification policy without implying a successful run", () => {
  const label = reserved => kindFieldLabel({ kinds: { Action: { reserved } } }, "Action", "verified");
  assert.equal(label(true), "Verification configured");
  assert.equal(label(false), "Verified");
});

test("a kind without a title reads as words, with its abbreviations whole", () => {
  assert.equal(kindTitle({ kinds: {} }, "SFCheck"), "SF check");
  assert.equal(kindTitle({ kinds: {} }, "SdlcLayer"), "SDLC layer");
  assert.equal(kindTitle({ kinds: { SdlcLayer: { title: "Layer" } } }, "SdlcLayer"), "Layer");
});

test("a scorecard that has scored nothing is told from one that leaves an entity out", () => {
  const D = { scores: { silent: { "crate:a": { level: "skipped" } }, some: { "crate:a": { level: "skipped" }, "crate:b": { level: "none" } } } };
  assert.equal(scoredNothing(D, "silent"), true);
  assert.equal(scoredNothing(D, "never-ran"), true);
  assert.equal(scoredNothing(D, "some"), false);
});
