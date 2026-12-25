// Fitting for Node's built-in test coverage (the same `node --test` CI already runs).
// Node still reports coverage on its own with `--experimental-test-coverage`.
// This script turns that LCOV into portal records. It is not a scored source file.
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

// Suites in .github/workflows/ci.yml that use node:test and do not need the
// seikika binary. pilot.test.mts and scripts/github-emulate need that binary.
export const SUITES = [
  "npm/report-ui/scripts/review-map.test.mjs",
  "npm/report-ui/scripts/cascade-filter.test.mjs",
  "scripts/check-coupling.test.mjs",
  "scripts/js-coverage.test.mjs",
];

const SKIP = /(^|\/)node_modules\/|\.(test|spec)\.m?[jt]s$|(^|\/)js-coverage\.mjs$/;

/** @typedef {{line: number, hits: number}} LineHit */
/** @typedef {ReturnType<typeof summarize>} FileCoverage */

/**
 * @param {string} lcov
 * @param {readonly string[]} packages
 */
export function coverageRecords(lcov, packages) {
  /** @type {Map<string, FileCoverage & {tool: string}>} */
  const grouped = new Map();
  for (const file of fileCoverage(lcov)) {
    const path = packageFor(file.path, packages);
    if (!path) continue;
    const bucket = grouped.get(path) ?? {
      path,
      tool: "node:test",
      covered: 0,
      total: 0,
      uncoveredLines: [],
      uncoveredLineCount: 0,
    };
    bucket.covered += file.covered;
    bucket.total += file.total;
    bucket.uncoveredLines.push(...file.uncoveredLines);
    bucket.uncoveredLineCount += file.uncoveredLineCount;
    grouped.set(path, bucket);
  }
  return [...grouped.values()]
    .sort((a, b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0)
    .map(bucket => ({
      path: bucket.path,
      tool: bucket.tool,
      linePercent: bucket.total === 0 ? 100 : Math.round((bucket.covered * 100) / bucket.total),
      uncoveredLines: bucket.uncoveredLines,
      uncoveredLineCount: bucket.uncoveredLineCount,
    }));
}

/** @param {string} lcov */
function fileCoverage(lcov) {
  /** @type {FileCoverage[]} */
  const records = [];
  /** @type {string | null} */
  let path = null;
  /** @type {LineHit[]} */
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

/**
 * @param {string} path
 * @param {LineHit[]} lines
 */
function summarize(path, lines) {
  const uncovered = lines.filter(line => line.hits === 0).map(line => line.line);
  const total = lines.length;
  return {
    path,
    covered: total - uncovered.length,
    total,
    uncoveredLines: ranges(uncovered).map(range => `${path}:${range}`),
    uncoveredLineCount: uncovered.length,
  };
}

/**
 * @param {string} file
 * @param {readonly string[]} packages
 */
function packageFor(file, packages) {
  let best = null;
  let bestLen = -1;
  for (const pkg of packages ?? []) {
    const dir = pkg === "package.json" ? "" : pkg.slice(0, -"/package.json".length);
    const prefix = dir === "" ? "" : `${dir}/`;
    if (file.startsWith(prefix) && prefix.length > bestLen) {
      best = pkg;
      bestLen = prefix.length;
    }
  }
  return best;
}

/** @param {string} lcov */
function packagesOwning(lcov) {
  /** @type {Set<string>} */
  const found = new Set();
  for (const file of fileCoverage(lcov)) {
    let dir = dirname(file.path);
    for (;;) {
      const rel = dir === "." || dir === "" ? "package.json" : `${dir}/package.json`;
      if (!rel.includes("node_modules/") && existsSync(rel)) {
        found.add(rel);
        break;
      }
      if (dir === "." || dir === "") break;
      const parent = dirname(dir);
      if (parent === dir) break;
      dir = parent;
    }
  }
  return [...found];
}

/** @param {number[]} lines */
function ranges(lines) {
  /** @type {string[]} */
  const out = [];
  /** @type {number | null} */
  let start = null;
  let previous = 0;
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
    const text = readFileSync(lcov, "utf8");
    for (const record of coverageRecords(text, packagesOwning(text))) {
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
