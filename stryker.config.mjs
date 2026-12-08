export default {
  mutate: [
    "npm/report-ui/src/lib/standing.ts",
    "npm/ui-kit/src/grid-aggregate.ts",
  ],
  testRunner: "command",
  commandRunner: {
    command: "node --test --test-isolation=none npm/report-ui/scripts/standing.test.mjs npm/ui-kit/grid-aggregate.test.mjs",
  },
  // The command runner has no way to measure coverage for individual mutants.
  coverageAnalysis: "off",
  ignorePatterns: ["/target"],
  concurrency: 2,
  timeoutMS: 15000,
  reporters: ["clear-text", "progress", "json"],
  jsonReporter: { fileName: "target/mutation/js/mutation.json" },
  tempDirName: "target/mutation/stryker-tmp",
};
