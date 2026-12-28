import assert from "node:assert/strict";
import { test } from "node:test";
import { coverageRecords } from "./js-coverage.mjs";

const packages = [
  "package.json",
  "npm/report-ui/package.json",
  "scripts/github-emulate/package.json",
];

const lcov = [
  "SF:npm/report-ui/scripts/review-map.mjs",
  "DA:1,1",
  "DA:2,1",
  "end_of_record",
  "SF:npm/report-ui/src/gap.mjs",
  "DA:10,1",
  "DA:12,0",
  "DA:13,0",
  "DA:14,0",
  "end_of_record",
  "SF:scripts/check-coupling.mjs",
  "DA:1,1",
  "end_of_record",
  "SF:scripts/github-emulate/connector.mjs",
  "DA:1,1",
  "DA:2,0",
  "end_of_record",
  "SF:node_modules/typescript/lib/typescript.js",
  "DA:1,0",
  "end_of_record",
  "SF:npm/report-ui/scripts/review-map.test.mjs",
  "DA:1,0",
  "end_of_record",
  "SF:scripts/js-coverage.mjs",
  "DA:1,0",
  "end_of_record",
].join("\n");

test("Node LCOV becomes one coverage record per package", () => {
  const records = coverageRecords(lcov, packages);
  const byPath = Object.fromEntries(records.map(record => [record.path, record]));
  assert.deepEqual(Object.keys(byPath).sort(), [
    "npm/report-ui/package.json",
    "package.json",
    "scripts/github-emulate/package.json",
  ]);
  // Two files in one package: 3 covered lines and 3 missed, so 50 percent.
  assert.deepEqual(byPath["npm/report-ui/package.json"], {
    path: "npm/report-ui/package.json",
    tool: "node:test",
    linePercent: 50,
    uncoveredLines: ["npm/report-ui/src/gap.mjs:12-14"],
    uncoveredLineCount: 3,
  });
  assert.deepEqual(byPath["package.json"], {
    path: "package.json",
    tool: "node:test",
    linePercent: 100,
    uncoveredLines: [],
    uncoveredLineCount: 0,
  });
  assert.deepEqual(byPath["scripts/github-emulate/package.json"].uncoveredLines, [
    "scripts/github-emulate/connector.mjs:2",
  ]);
});

test("nested packages own their lines without capturing siblings with the same prefix", () => {
  const paths = ["package.json", "app/package.json", "app/lib/package.json"];
  const input = [
    "SF:app/lib/a.js", "DA:1,0", "end_of_record",
    "SF:app/library/b.js", "DA:1,1", "end_of_record",
    "SF:apple/c.js", "DA:1,0", "DA:2,1", "end_of_record",
  ].join("\n");
  for (const order of [paths, [...paths].reverse()]) {
    const records = coverageRecords(input, order);
    assert.deepEqual(Object.fromEntries(records.map(r => [r.path, [r.linePercent, r.uncoveredLines]])), {
      "package.json": [50, ["apple/c.js:1"]],
      "app/package.json": [100, []],
      "app/lib/package.json": [0, ["app/lib/a.js:1"]],
    });
  }
});
