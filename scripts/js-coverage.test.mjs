import assert from "node:assert/strict";
import { test } from "node:test";
import { coverageRecords } from "./js-coverage.mjs";

const lcov = [
  "SF:npm/covered.mjs",
  "DA:1,1",
  "DA:2,4",
  "end_of_record",
  "SF:scripts/partial.mjs",
  "DA:10,1",
  "DA:12,0",
  "DA:13,0",
  "DA:14,0",
  "DA:16,2",
  "end_of_record",
  "SF:node_modules/typescript/lib/typescript.js",
  "DA:1,1",
  "end_of_record",
  "SF:npm/report-ui/scripts/review-map.test.mjs",
  "DA:1,1",
  "end_of_record",
  "SF:scripts/js-coverage.mjs",
  "DA:1,0",
  "end_of_record",
].join("\n");

test("Node LCOV becomes one record per maintained source file", () => {
  const records = coverageRecords(lcov);
  assert.deepEqual(records.map(record => record.path), ["npm/covered.mjs", "scripts/partial.mjs"]);
  assert.deepEqual(records[0], {
    path: "npm/covered.mjs",
    tool: "node:test",
    linePercent: 100,
    uncoveredLines: [],
    uncoveredLineCount: 0,
  });
  assert.deepEqual(records[1], {
    path: "scripts/partial.mjs",
    tool: "node:test",
    linePercent: 40,
    uncoveredLines: ["12-14"],
    uncoveredLineCount: 3,
  });
});
