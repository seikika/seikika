#!/usr/bin/env node
// @ts-check
// Find browser-test reads that can see the page from before the last action.
//
// Playwright waits for an element before acting on it, and a click or key press returns once any
// navigation it starts has committed, not once the new page has rendered. count(),
// allTextContents(), allInnerTexts(), evaluateAll(), isVisible() and isHidden() never wait, so
// between an action and the next wait they can read the old page: they returned [] for a package
// guide's parameter rows on a slow CI runner, and a `count() === 0` can pass without checking
// anything. Wait for something on the new page first, or poll with waitForCount() from
// npm/report-ui/scripts/browser-wait.mjs. A read that is settled on purpose takes a
// `// settled: <reason>` comment on its line.
//
// It also finds scripts that launch Chromium without reading PLAYWRIGHT_CHROMIUM_EXECUTABLE. They
// fail where the installed browser is not the build that their Playwright expects.
//
//   node scripts/check-browser-waits.mjs [FILE...]   (default: every tracked browser script but unit tests)
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const ACTION = /\.(press|click|dblclick|tap|check|uncheck|selectOption|fill)\(/;
const WAIT = /\bwaitFor\w*\(|\.goto\(/;
const READ = /\.(count|allTextContents|allInnerTexts|evaluateAll|isVisible|isHidden)\(\)/;
const SCOPE = /^(async\s+)?(function\b|\(?[\w\s,{}]*\)?\s*=>\s*\{$)|^"[^"]+":\s*async\b|^\}/;

/** Lines in `source` where a non-waiting read follows an action with no wait in between.
 * @param {string} source
 */
export function findRaces(source) {
  /** @type {{ line: number, action: number, text: string }[]} */
  const races = [];
  let action = 0;
  source.split("\n").forEach((raw, index) => {
    const line = raw.trim();
    if (!line || line.startsWith("//")) return;
    if (SCOPE.test(line)) action = 0;
    if (action && READ.test(line) && !WAIT.test(line) && !/\/\/ settled: \S/.test(line)) {
      races.push({ line: index + 1, action, text: line });
    }
    if (WAIT.test(line)) action = 0;
    if (ACTION.test(line)) action = index + 1;
  });
  return races;
}

/** The line in `source` that launches Chromium, if it ignores the browser that the environment names.
 * @param {string} source
 */
export function findFixedLaunch(source) {
  if (source.includes("PLAYWRIGHT_CHROMIUM_EXECUTABLE")) return 0;
  const code = source.replace(/^[ \t]*\/\/.*$/gm, "");
  const launch = /\bchromium\s*\.\s*launch\w*\(/.exec(code);
  return launch ? code.slice(0, launch.index).split("\n").length : 0;
}

function browserScripts() {
  return execFileSync("git", ["ls-files", "*.mjs", "*.cjs"], { encoding: "utf8" }).split("\n")
    // Unit tests (`*.test.mjs`) drive no browser; this checker's own test holds browser code in strings.
    .filter(file => file && !file.endsWith(".test.mjs") && /\bgetByRole\(|\bchromium\b/.test(readFileSync(file, "utf8")));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = process.argv.length > 2 ? process.argv.slice(2) : browserScripts();
  const findings = files.flatMap(file => findRaces(readFileSync(file, "utf8")).map(race => ({ file, ...race })));
  for (const { file, line, action, text } of findings) {
    console.log(`${file}:${line}: reads without waiting after the action on line ${action}: ${text.slice(0, 120)}`);
  }
  const launches = files.flatMap(file => {
    // A benchmark's harness stays as it ran, and runs in an image with a browser of its own.
    if (/^experiments\/[^/]+\/harness\//.test(file)) return [];
    const line = findFixedLaunch(readFileSync(file, "utf8"));
    return line ? [`${file}:${line}`] : [];
  });
  for (const place of launches) {
    console.log(`${place}: pass executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined, so another installed browser can run it`);
  }
  console.log(`${files.length} browser scripts: ${findings.length} read(s) that may see the previous page, ${launches.length} launch(es) that ignore PLAYWRIGHT_CHROMIUM_EXECUTABLE.`);
  process.exit(findings.length + launches.length ? 1 : 0);
}
