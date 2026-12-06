import assert from "node:assert/strict";
import test from "node:test";
import { failureDetail } from "./probe-failure.mjs";

test("a probe failure names the probe line that threw and the locator's last steps", () => {
  const error = new Error([
    "locator.click: Timeout 30000ms exceeded.",
    "Call log:",
    ...Array.from({ length: 8 }, (_, i) => `\u001b[2m  - step ${i + 1}\u001b[22m`),
  ].join("\n"));
  error.stack = [
    "Error: locator.click: Timeout 30000ms exceeded.",
    "    at file:///repo/npm/report-ui/node_modules/playwright-core/lib/client/locator.js:91:12",
    "    at pick (file:///repo/npm/report-ui/scripts/probe.mjs:238:57)",
    "    at async file:///repo/npm/report-ui/scripts/probe.mjs:251:5",
  ].join("\n");
  assert.deepEqual(failureDetail(error, "probe.mjs"), {
    message: "locator.click: Timeout 30000ms exceeded.",
    detail: ["at probe.mjs:238", "- step 3", "- step 4", "- step 5", "- step 6", "- step 7", "- step 8"],
  });
});

test("an assertion without a call log or a probe frame keeps only its message", () => {
  const error = new Error("Expected values to be strictly equal:\n\n1 !== 2\n");
  error.stack = "AssertionError: Expected values\n    at other.mjs:4:2";
  assert.deepEqual(failureDetail(error, "probe.mjs"), { message: "Expected values to be strictly equal:", detail: [] });
  assert.deepEqual(failureDetail("plain", "probe.mjs"), { message: "plain", detail: [] });
});
