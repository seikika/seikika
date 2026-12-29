import assert from "node:assert/strict";
import { test } from "node:test";
import { findFixedLaunch, findRaces } from "./check-browser-waits.mjs";

test("a read between an action and the next wait is a race, wherever it sits", () => {
  const source = [
    "await link.press('Enter');",
    "assert.equal(new URL(page.url()).pathname, '/reference/');",
    "const rows = content.locator('tbody tr');",
    "assert.deepEqual(await rows.allTextContents(), names);",
  ].join("\n");
  const expected: ReturnType<typeof findRaces> = [
    { line: 4, action: 1, text: "assert.deepEqual(await rows.allTextContents(), names);" },
  ];
  assert.deepEqual(findRaces(source), expected);
});

test("a wait, a settled comment or a new probe ends the window", () => {
  const source = [
    "await link.click();",
    "await page.getByRole('heading', { level: 1 }).waitFor();",
    "assert.equal(await rows.count(), 3);",
    "await filter.selectOption('a');",
    "assert.equal(await rows.count(), 3); // settled: the filter runs synchronously in the click handler",
    "await tab.click();",
    "},",
    "\"pages-next--story\": async page => {",
    "assert.equal(await page.getByRole('tab').count(), 1);",
    "await more.click();",
    "await waitForCount(cards, 4);",
    "assert(await more.isHidden());",
  ].join("\n");
  assert.deepEqual(findRaces(source), []);
});

test("a read before any action is not a race", () => {
  assert.deepEqual(findRaces("await page.goto(url);\nassert.equal(await tabs.count(), 1);"), []);
});

test("a launch must read the browser that the environment names", () => {
  const fixed = "const { chromium } = require('playwright');\nconst browser = await chromium.launch({ headless: true });";
  assert.equal(findFixedLaunch(fixed), 2);
  assert.equal(findFixedLaunch(fixed.replace("headless: true", "executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE")), 0);
  assert.equal(findFixedLaunch("const browser = await launchChromium();"), 0);
  assert.equal(findFixedLaunch("// chromium.launch() needs a browser\nconst context = await chromium\n  .launchPersistentContext(dir);"), 2);
});
