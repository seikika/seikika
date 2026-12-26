// A11 in a real browser: open an entity page, change the source (mock GitHub), click Refresh,
// and expect the page to re-render at a newer snapshot with the change.
// Usage: node scripts/ui-a11.cjs <seikika url> <mock github url>
const { chromium } = require("playwright");
(async () => {
  const [url, gh] = process.argv.slice(2);
  const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
  const page = await browser.newPage();
  page.on("console", (m) => m.type() === "error" && console.error("  browser:", m.text()));
  const refreshCommands = [];
  let refreshWrites = 0;
  let synchronizationResponse = false;
  page.on("request", (request) => {
    if (request.method() === "POST" && new URL(request.url()).pathname.endsWith("/refresh")) refreshWrites++;
  });
  // A publish during the command long poll invalidates the response. Retrying the
  // GET must recover without submitting the connector request a second time.
  await page.route("**/v1/commands/**", async (route) => {
    synchronizationResponse = true;
    await route.fulfill({ status: 503, json: { code: "snapshot-not-ready" } });
  }, { times: 1 });
  page.on("response", (r) => {
    if (r.status() === 200 && new URL(r.url()).pathname.startsWith("/v1/commands/")) {
      refreshCommands.push(r.json());
    }
  });
  // Name the failing request: a bare console error doesn't say which resource it was.
  page.on("response", async (r) => {
    if (r.status() >= 400) console.error(`  http ${r.status()} ${r.request().method()} ${r.url()} ${(await r.text().catch(() => "")).slice(0, 200)} snapshot=${r.headers()["x-seikika-snapshot"] ?? "?"}`);
  });
  await page.goto(`${url}/e/repository%3Apayments-api?as=alice`);
  await page.getByRole("heading", { name: "Payments API" }).waitFor();
  const before = await page.locator(".portal-snapshot code").first().textContent();
  // The rule sits in its scorecard's row of the report card, which may start folded.
  const ruleId = page.locator(".rid", { hasText: "branch-protected" });
  const failedRule = page.locator(".report-card .rule.fail").filter({ has: ruleId });
  const ruleRow = page.locator("details.rc-row").filter({ has: ruleId }).first();
  const failedBefore = await failedRule.count() > 0;
  await fetch(`${gh}/_mock/repos/payments-api`, { method: "POST", body: JSON.stringify({ default_branch_protected: false }) });
  const started = Date.now();
  await page.getByRole("button", { name: "Refresh" }).click();
  try {
    await page.getByRole("status").filter({ hasText: "Refreshed at snapshot" }).waitFor({ timeout: 30000 });
  } catch (e) {
    console.error("  page text:", (await page.locator("main, body").first().innerText({ timeout: 2000 }).catch(() => "?")).slice(0, 400));
    throw e;
  }
  if (!synchronizationResponse || refreshWrites !== 1) throw new Error("Expected one refresh submission across the retry");
  const commands = await Promise.all(refreshCommands);
  const finalSnapshot = commands.at(-1)?.snapshot;
  if (!finalSnapshot || !(await page.getByRole("status").filter({ hasText: "Refreshed at snapshot" }).innerText()).includes(finalSnapshot)) {
    throw new Error("Refresh status must identify the final connector snapshot");
  }
  await page.waitForFunction((b) => document.querySelector(".portal-snapshot code")?.textContent !== b, before, { timeout: 10000 });
  const after = await page.locator(".portal-snapshot code").first().textContent();
  await ruleRow.waitFor({ state: "attached" });
  if (!(await ruleRow.evaluate(row => row.open))) await ruleRow.locator(":scope > summary").click();
  await failedRule.first().waitFor();
  await page.screenshot({ path: process.env.SCREENSHOT || "/tmp/a11.png", fullPage: true });
  console.log(`  snapshot ${before} → ${after} in ${Date.now() - started} ms; branch-protected ${failedBefore ? "failed" : "passed"} → failed`);
  // Terminal errors must not be retried. Repeated synchronization errors also
  // have a fixed budget. Stub the write to avoid triggering additional refreshes.
  await page.route("**/refresh", route => route.fulfill({ status: 202, json: { commands: ["test-command"] } }));
  for (const [status, code, expectedReads] of [
    [403, "forbidden", 1],
    [503, "unavailable", 1],
    [503, "snapshot-not-ready", 3],
  ]) {
    let reads = 0;
    const match = "**/v1/commands/test-command?*";
    const detail = "Refresh test: " + code;
    await page.route(match, (route) => {
      reads++;
      return route.fulfill({ status, json: { code, detail } });
    });
    await page.getByRole("button", { name: "Refresh" }).click();
    await page.getByRole("status").filter({ hasText: detail }).waitFor();
    if (reads !== expectedReads) throw new Error(`Expected ${expectedReads} polls on ${code}, got ${reads}`);
    await page.unroute(match);
  }
  await browser.close();
  if (before === after || failedBefore) process.exit(1);
})().catch((e) => { console.error(e); process.exit(1); });
