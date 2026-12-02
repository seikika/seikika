// Fitting for Node's built-in test coverage (the same `node --test` CI already runs).
// Node still reports coverage on its own with `--experimental-test-coverage`.
// This script turns that LCOV into portal records. It is not a scored source file.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

// Suites in .github/workflows/ci.yml that use node:test and do not need the
// seikika binary. pilot.test.mts and scripts/github-emulate need that binary.
export const SUITES = [
  "npm/report-ui/scripts/review-map.test.mjs",
  "scripts/check-coupling.test.mjs",
  "scripts/js-coverage.test.mjs",
];

const SKIP = /(^|\/)node_modules\/|\.(test|spec)\.m?[jt]s$|(^|\/)js-coverage\.mjs$/;

export function coverageRecords(lcov) {
  const records = [];
  let path = null;
  let lines = [];
  const finish = () => {
    if (path && !SKIP.test(path)) records.push(summarize(path, lines));
    path = null;
    lines = [];
  };
  for (const line of lcov.split("\n")) {
    if (line.startsWith("SF:")) {
      finish();
      path = line.slice(3).replaceAll("\\", "/");
    } else if (line.startsWith("DA:") && path) {
      const [number, hits] = line.slice(3).split(",");
      lines.push({ line: Number(number), hits: Number(hits) });
    } else if (line === "end_of_record") finish();
  }
  finish();
  return records;
}

function summarize(path, lines) {
  const uncovered = lines.filter(line => line.hits === 0).map(line => line.line);
  const total = lines.length;
  const covered = total - uncovered.length;
  return {
    path,
    tool: "node:test",
    linePercent: total === 0 ? 100 : Math.round((covered * 100) / total),
    uncoveredLines: ranges(uncovered),
    uncoveredLineCount: uncovered.length,
  };
}

function ranges(lines) {
  const out = [];
  let start = null;
  let previous = null;
  const push = () => {
    out.push(start === previous ? String(start) : `${start}-${previous}`);
  };
  for (const line of lines) {
    if (start === null) start = previous = line;
    else if (line === previous + 1) previous = line;
    else {
      push();
      start = previous = line;
    }
  }
  if (start !== null) push();
  return out;
}

function emit() {
  const dir = mkdtempSync(join(tmpdir(), "seikika-js-cov-"));
  const lcov = join(dir, "coverage.lcov");
  const spec = join(dir, "spec.txt");
  try {
    const result = spawnSync(process.execPath, [
      "--test",
      "--experimental-test-coverage",
      "--test-reporter=spec",
      "--test-reporter-destination", spec,
      "--test-reporter=lcov",
      "--test-reporter-destination", lcov,
      ...SUITES,
    ], { encoding: "utf8" });
    if (result.status !== 0) {
      try { console.error(readFileSync(spec, "utf8")); } catch { /* spec missing */ }
      if (result.stderr) console.error(result.stderr);
      process.exitCode = result.status ?? 1;
      return;
    }
    for (const record of coverageRecords(readFileSync(lcov, "utf8"))) {
      console.log(JSON.stringify({
        type: "record",
        kind: "js-coverage",
        externalId: `js-coverage:${record.path}`,
        data: record,
      }));
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) emit();
