// Waits for browser checks that read lists after an action. See scripts/check-browser-waits.mjs.

/**
 * Wait until `locator` matches `expected` elements, or until `expected(count)` holds, then return
 * the count. Unlike `count()` it does not read the page from before the last action.
 */
export async function waitForCount(locator, expected, { timeout = 10_000 } = {}) {
  const holds = typeof expected === "function" ? expected : count => count === expected;
  const deadline = Date.now() + timeout;
  for (;;) {
    const count = await locator.count();
    if (holds(count)) return count;
    if (Date.now() > deadline) {
      const wanted = typeof expected === "function" ? "a count that satisfies " + expected : String(expected);
      throw new Error(`waitForCount: ${locator} matched ${count} element(s), not ${wanted}, after ${timeout} ms`);
    }
    await new Promise(resolve => setTimeout(resolve, 50));
  }
}

// Open the phone's section list before interacting with a report tab.
export async function showSections(page) {
  const nav = page.getByRole("navigation", { name: "Report sections" });
  await nav.waitFor();
  const toggle = nav.getByRole("button", { name: /All sections/, expanded: false });
  if (await toggle.isVisible()) await toggle.click();
}
