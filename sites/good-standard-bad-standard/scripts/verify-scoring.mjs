import { grade } from "../public/compatibility/v1/grade.mjs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import {
  asRecord,
  collect,
  engineRuleId,
  rubric,
  verdict,
} from "../scoring/evidence.mjs";

const entry = { id: "fixture", name: "A standard" };
const source = "https://example.org/test-run";
const catalogOnly = {
  ...entry,
  source,
  standard: "Defined practice",
  command: "check",
  prompt: "Use this tool.",
  package: {
    name: "vendor-integration",
    source,
    install: "install vendor-integration",
  },
};
assert.deepEqual(asRecord(catalogOnly), asRecord(entry));
const noPassingChecks = {
  rules: Object.fromEntries(rubric.map(({ id }) => [engineRuleId(id), "fail"])),
};
assert.equal(verdict(catalogOnly, noPassingChecks).unknown, rubric.length);
const contrary = {
  status: "contrary",
  reviewedOn: "2026-11-27",
  source,
  detail: "The tested input passes despite a documented failure expectation.",
};
const partial = { ...entry, evidence: { conformance: contrary } };
assert.equal(verdict(partial, noPassingChecks).unknown, rubric.length - 1);
assert.equal(verdict(partial, noPassingChecks).contrary, 1);
assert.equal(verdict(partial, noPassingChecks).total, rubric.length);
assert.equal(verdict(partial, noPassingChecks).passed, 0);
const run = { harness: "Example A", source, result: "pass" };
const portability = { ...contrary, status: "verified", tests: [run] };
assert.throws(
  () => collect({ ...entry, evidence: { portability } }),
  /distinct named harnesses/,
);
assert.throws(
  () =>
    collect({
      ...entry,
      evidence: {
        portability: {
          ...portability,
          tests: [run, { ...run, harness: " Example A " }],
        },
      },
    }),
  /distinct named harnesses/,
);
for (const tests of [
  [
    { ...run, harness: "OpenAI Codex CLI" },
    { ...run, harness: "codex" },
  ],
  [
    { ...run, harness: "Claude Code" },
    { ...run, harness: "Anthropic Claude-Code" },
  ],
  [run, { ...run, harness: "Example B", result: "fail" }],
]) {
  assert.throws(() =>
    collect({ ...entry, evidence: { portability: { ...portability, tests } } }),
  );
}
const portable = {
  ...entry,
  evidence: {
    portability: {
      ...portability,
      tests: [run, { ...run, harness: "Example B" }],
    },
  },
};
const derived = { rules: { ...noPassingChecks.rules, portability: "pass" } };
assert.equal(verdict(portable, derived).passed, 1);
assert.equal(
  verdict(portable, derived).rules.find((rule) => rule.id === "portability")
    .tests.length,
  2,
);
assert.throws(() => verdict(portable, noPassingChecks), /disagree/);
assert.throws(
  () =>
    collect({
      ...entry,
      evidence: { ci: { status: "verified", detail: "A CI configuration." } },
    }),
  /HTTPS source/,
);

const failing = { ...run, harness: "Example B", result: "fail" };
const blocked = { ...run, harness: "Example B", result: "inconclusive" };
function assessTrial(status, tests) {
  return collect({
    ...entry,
    evidence: { portability: { ...contrary, status, tests } },
  }).portability;
}
assert.equal(assessTrial("unknown", [blocked]).status, "unknown");
assert.throws(() => assessTrial("contrary", [failing]), /scoped comparison/);
assert.throws(
  () => assessTrial("contrary", [run, blocked]),
  /scoped comparison/,
);
assert.equal(assessTrial("contrary", [run, failing]).status, "contrary");
const mixed = [run, failing, { ...run, harness: "Example C" }];
assert.equal(assessTrial("verified", mixed).tests.length, 3);
assert.throws(() => assessTrial("contrary", mixed), /scoped comparison/);

assert.throws(
  () =>
    collect({
      ...entry,
      evidence: { measurement: { ...contrary, reviewedOn: "2026-02-30" } },
    }),
  /valid review date/,
);
assert.throws(
  () =>
    collect({
      ...entry,
      evidence: { measurement: { ...contrary, reviewedOn: undefined } },
    }),
  /valid review date/,
);
assert.equal(
  verdict(partial, noPassingChecks).rules.find(
    (rule) => rule.id === "conformance",
  ).reviewedOn,
  "2026-11-27",
);

// Exercise the published kit through its actual command-line entry point.

execFileSync(
  process.execPath,
  [
    fileURLToPath(
      new URL("../public/compatibility/v1/grade.mjs", import.meta.url),
    ),
    "--self-test",
  ],
  { stdio: "inherit" },
);

const packet = (name) =>
  JSON.parse(
    readFileSync(
      new URL("../public/compatibility/v1/" + name, import.meta.url),
      "utf8",
    ),
  );
const cases = packet("cases.json");
const referenceKey = packet("expected.json");
const calibration = packet("review.json");
assert.deepEqual(
  new Set(cases.map((item) => item.dimension)),
  new Set(rubric.map((dimension) => dimension.id)),
);
assert.equal(calibration.reviews.length, 2);
for (const review of calibration.reviews) {
  assert.deepEqual(
    Object.keys(review.answers).sort(),
    Object.keys(referenceKey).sort(),
  );
  for (const [id, answer] of Object.entries(review.answers)) {
    assert.ok(
      answer.reason &&
        ["verified", "contrary", "unknown"].includes(answer.status),
      id,
    );
  }
}
assert.equal(
  calibration.initialKey[calibration.decision.id],
  calibration.decision.initial,
);
assert.equal(referenceKey[calibration.decision.id], calibration.decision.final);
assert.notEqual(calibration.decision.initial, calibration.decision.final);

for (const malformed of [42, "made-up", null]) {
  assert.throws(
    () => grade({ median: malformed }, referenceKey),
    /Invalid status/,
  );
}
assert.equal(grade({}, referenceKey).matched, 0);
