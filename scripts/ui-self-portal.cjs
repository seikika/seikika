// Seikika's own portal in a real browser, on a desktop and a phone: each page readers start from
// shows its content in time, fits the screen and leads somewhere, and pages that count the same
// thing agree. Usage: node scripts/ui-self-portal.cjs <seikika url> <pages.json from the inventory>
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { chromium } = require("playwright");

const [base, inventory] = process.argv.slice(2);
/** Generous for an unoptimized build on a shared machine. The fault this guards against took 105 s. */
const PATIENCE = 20_000;
/** A page about one thing is opened on the thing with the longest names and the most to show. */
const EXAMPLES = { "entity/:id": "entity/crate%3Aseikika-api", search: "search?q=ratchet" };
const OWNER = "group:maintainers";

async function open(page, hash) {
  await page.goto("about:blank");
  await page.goto(`${base}/?as=maintainer#${hash}`);
  // The shell shows at once, so wait for the page's own content instead. Loading messages are lines
  // of their own that end in "…"; a search result may quote a page that says "Loading".
  await page.waitForFunction(() => {
    const main = document.querySelector("main");
    return main && !main.querySelector("[aria-busy=true]") && !/^Loading .*…$/m.test(main.innerText) && main.innerText.length > 80;
  }, null, { timeout: PATIENCE });
}

async function entryPages(context, size, pages) {
  const failures = [];
  for (const { id, route } of pages) {
    const page = await context.newPage();
    page.on("pageerror", (error) => failures.push(`${id} (${size}): ${error.message}`));
    const hash = EXAMPLES[route] ?? route;
    assert.ok(!hash.includes(":"), `give ${id} an example address in EXAMPLES`);
    try {
      await open(page, hash);
      const sideways = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      if (sideways > 0) failures.push(`${id} (${size}): ${sideways} px wider than the screen`);
      const text = await page.locator("main").innerText();
      if (/No entity has the id|Not found|Not read yet/.test(text)) failures.push(`${id} (${size}): says that its subject was not found`);
    } catch (error) {
      failures.push(`${id} (${size}): no content after ${PATIENCE / 1000} s: ${error.message.split("\n")[0]}`);
    }
    if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/${id}-${size}.png` });
    await page.close();
  }
  return failures;
}

/** The owner that pages name has a page that says how to reach them, and Home counts what it counts. */
async function ownerLeadsSomewhere(context) {
  const page = await context.newPage();
  await open(page, EXAMPLES["entity/:id"]);
  await page.locator("main").getByRole("link", { name: "Seikika maintainers" }).first().click();
  await page.getByRole("link", { name: "Open an issue" }).first().waitFor({ timeout: PATIENCE });
  const owns = await page.locator(".own-rows h3", { hasText: /^Owns/ }).innerText();
  const home = await (await fetch(`${base}/v1/views/home`, { headers: { "x-seikika-user": "maintainer" } })).json();
  assert.deepEqual(home.teams, [OWNER]);
  assert.equal(Number(owns.replace(/\D/g, "")), home.owned.length, "the team's page and Home count the same things");
}

/** The handbook leads the list, and a word from it finds a page that opens. */
async function documentationIsFound(context) {
  const page = await context.newPage();
  await open(page, "docs");
  assert.equal(await page.locator(".docs-entities a").first().innerText(), "seikika/seikika");
  await open(page, EXAMPLES.search);
  await page.locator(".docs-results a").first().click();
  await page.locator("article.doc-page").waitFor({ timeout: PATIENCE });
}

/** Going back from what a list led to finds the search, the place and the link the reader left. */
async function backKeepsThePlace(context) {
  const page = await context.newPage();
  await open(page, "catalog");
  const box = page.getByRole("searchbox", { name: "Search kinds or entities" });
  await box.fill("seikika-");
  await page.locator(".kcard-more a").first().waitFor();
  for (const [from, links] of [["catalog", ".kcard-m a"], ["search?q=ratchet", ".portal-list a, .docs-results a"]]) {
    if (from !== "catalog") await open(page, from);
    // Results can arrive before the catalog that the next page needs.
    await page.getByText("Account:").first().waitFor({ state: "attached", timeout: PATIENCE });
    const link = page.locator(links).last();
    await link.scrollIntoViewIfNeeded();
    const left = await page.evaluate(() => scrollY);
    const href = await link.getAttribute("href");
    await link.press("Enter");
    await page.waitForFunction((hash) => location.hash === hash, href);
    // The page that was opened has to be there before the reader leaves it. A result can lead to a
    // section, which then has the focus in place of the page's own heading.
    await page.waitForFunction(() => document.activeElement?.matches("h2, h3, h4"), null, { timeout: PATIENCE });
    await page.goBack();
    await page.waitForFunction((href) => document.activeElement?.getAttribute("href") === href, href, { timeout: PATIENCE })
      .catch(() => assert.fail(`${from}: Back does not return to ${href}`));
    const now = await page.evaluate(() => scrollY);
    assert.ok(Math.abs(now - left) < 40, `${from}: left at ${left} px and came back at ${now} px`);
    if (from === "catalog") assert.equal(await box.inputValue(), "seikika-");
  }
}

/** A long table on Home comes back scrolled to the row that the reader opened. */
async function backFindsTheRow(context) {
  const page = await context.newPage();
  await open(page, "overview");
  const rows = page.locator(".portal-teams .grid-scroll");
  await rows.locator("tbody a").first().waitFor({ timeout: PATIENCE });
  await rows.evaluate((box) => { box.scrollTop = box.scrollHeight / 2; });
  // The grid mounts the rows in view, and keeps the place a moment after the scroll ends.
  await page.waitForTimeout(500);
  const middle = await rows.evaluate((box) => {
    const view = box.getBoundingClientRect();
    return [...box.querySelectorAll("tbody a")].find((a) => a.getBoundingClientRect().top > view.top + view.height / 2).getAttribute("href");
  });
  await rows.locator(`tbody a[href="${middle}"]`).press("Enter");
  await page.waitForFunction(() => document.activeElement?.matches("h2"), null, { timeout: PATIENCE });
  await page.goBack();
  await page.waitForFunction((href) => document.activeElement?.getAttribute("href") === href, middle, { timeout: PATIENCE })
    .catch(() => assert.fail(`Home: Back does not return to ${middle}`));
}

/** Search results stay narrowed to a kind, and a link that the page has twice gets the focus where it was. */
async function backFindsTheSameLink(context) {
  const page = await context.newPage();
  await open(page, "search?q=manifest");
  const kind = page.getByRole("group", { name: "Show results of one kind" }).getByRole("button").nth(1);
  await kind.press("Enter", { timeout: PATIENCE });
  await page.locator(".portal-list a").first().press("Enter");
  await page.waitForFunction(() => document.activeElement?.matches("h2"), null, { timeout: PATIENCE });
  await page.goBack();
  await page.waitForFunction(() => document.querySelector(".portal-narrow button:nth-child(2)")?.getAttribute("aria-pressed") === "true", null, { timeout: PATIENCE })
    .catch(() => assert.fail("Search: Back forgets the kind that the results were narrowed to"));
  await page.evaluate(() => { location.hash = "search?q=ratchet"; });
  await page.waitForFunction(() => document.querySelector(".portal-narrow button")?.getAttribute("aria-pressed") === "true", null, { timeout: PATIENCE })
    .catch(() => assert.fail("Search: a new search starts narrowed to the kind of the last one"));
  await page.goBack();
  await page.waitForFunction(() => document.querySelector(".portal-narrow button:nth-child(2)")?.getAttribute("aria-pressed") === "true", null, { timeout: PATIENCE })
    .catch(() => assert.fail("Search: Back to an earlier search forgets its kind"));
  await open(page, "overview");
  await page.locator('.portal-teams a[href="#catalog"]').press("Enter", { timeout: PATIENCE });
  await page.waitForFunction(() => document.activeElement?.matches("h2"), null, { timeout: PATIENCE });
  await page.goBack();
  await page.waitForFunction(() => document.activeElement?.closest(".portal-teams") && document.activeElement.getAttribute("href") === "#catalog", null, { timeout: PATIENCE })
    .catch(() => assert.fail("Home: Back goes to another link with the same address"));
}

/** Links that stay on the page bring the reader to the section they name, and the focus with them. */
async function linksWithinAPageLand(context) {
  const page = await context.newPage();
  await open(page, `docs?entity=${encodeURIComponent("repo:seikika/seikika")}`);
  await page.getByText("On this page", { exact: true }).click();
  const link = page.locator(".docs-contents a").last();
  const title = await link.innerText();
  await link.press("Enter");
  await page.waitForFunction((title) => {
    const at = document.activeElement;
    return at?.matches("h2, h3, h4") && at.textContent.trim() === title && scrollY > 0 && at.getBoundingClientRect().top < innerHeight;
  }, title, { timeout: PATIENCE }).catch(() => assert.fail(`Documentation: "On this page" does not lead to ${title}`));
  await open(page, "overview");
  await page.getByText("Results for the whole catalog").press("Enter");
  await page.waitForFunction(() => document.activeElement?.matches(".hero, .briefing"), null, { timeout: PATIENCE })
    .catch(() => assert.fail("Home: the link to the results does not lead to them"));
}

/** Whoever types a whole name finds that thing first, however many ids hold the same word. */
async function searchFindsTheName(context) {
  const page = await context.newPage();
  for (const name of ["seikika-api", "seikika/seikika"]) {
    await open(page, `search?q=${encodeURIComponent(name)}`);
    await page.locator(".portal-list a").first().waitFor({ timeout: PATIENCE });
    assert.equal(await page.locator(".portal-list a").first().innerText(), name);
  }
}

/** Operations names every source that could not be read, before the long list of all of them. */
async function failuresAreNamed(context) {
  const { connectors } = await (await fetch(`${base}/v1/views/ops`, { headers: { "x-seikika-user": "maintainer" } })).json();
  const page = await context.newPage();
  await open(page, "operations");
  const problems = await page.locator(".ops-list").first().innerText().catch(() => "");
  await page.locator('a[href^="#entity/connector"]').first().waitFor({ timeout: PATIENCE })
    .catch(() => assert.fail("Operations links no connector to its page"));
  for (const { name, failed_reads: failed } of connectors) {
    if (Object.keys(failed).length) assert.ok(problems.includes(`${name} could not be read`), `Operations does not say that ${name} failed`);
  }
}

(async () => {
  const pages = JSON.parse(readFileSync(inventory, "utf8"));
  assert.ok(pages.length > 0, "no page is marked @entry");
  const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined });
  const failures = [];
  for (const [size, width, height] of [["desktop", 1280, 800], ["phone", 390, 844]]) {
    const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
    failures.push(...await entryPages(context, size, pages));
    if (size === "desktop") {
      await ownerLeadsSomewhere(context);
      await documentationIsFound(context);
      await searchFindsTheName(context);
      await backKeepsThePlace(context);
      await failuresAreNamed(context);
      await backFindsTheRow(context);
      await backFindsTheSameLink(context);
      await linksWithinAPageLand(context);
    }
    await context.close();
  }
  await browser.close();
  assert.deepEqual(failures, []);
  console.log(`${pages.length} pages at two sizes: ${pages.map(({ id }) => id).join(", ")}`);
})().catch((error) => { console.error(error); process.exit(1); });
