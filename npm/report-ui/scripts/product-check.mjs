// Exercise the same observations used for signed product measurements on
// disposable browser pages. Keep these faults out of the issuing path.
import assert from "node:assert/strict";
import { launchChromium } from "./chromium.mjs";
import { fixture, observe, pair, search } from "./product.mjs";

const browser = await launchChromium();
const html = fixture();

async function qualification(width) {
  await observe(browser, html, "#catalog/Workflow?view=cards", width, async (page, list) => {
    const sample = () => pair(page, list);
    assert.deepEqual(await sample(), {
      affected_bronze: true, control_bronze: true,
      affected_inline_provisional: true, control_inline_provisional: false,
    });
    assert.equal(await page.locator(".level-summary").innerText(),
      "Each workflow counts once at its lowest level across applicable scorecards.");
    const card = list.locator(".kind-card").filter({ hasText: "workflow:.github/workflows/claude-code-review.yaml" });
    const tag = card.locator(".unassessed-tag");
    const label = card.locator(".kind-card-sc").filter({ hasText: "CI reliability" });
    assert.ok(await label.evaluate(e => e.scrollWidth <= e.clientWidth), "Read the full scorecard name");
    assert.equal(await tag.innerText(), "Provisional · 3 missing check results");
    // A plain span with an aria-label can have the right attribute but lose its
    // qualification in accessible reading order.
    const row = card.getByRole("listitem").filter({ hasText: "CI reliability" });
    const tree = await row.ariaSnapshot();
    assert.match(tree, /CI reliability[\s\S]*level bronze, Provisional · 3 missing check results/);
    assert.equal(tree.split("Provisional").length, 2, "Announce the qualification once");
    assert.doesNotMatch(await card.getByRole("listitem").filter({ hasText: "CI speed" }).ariaSnapshot(), /Provisional/);
    for (const style of ["opacity:0", "color:transparent", "clip-path:inset(100%)"]) {
      await tag.evaluate((el, value) => { el.style.cssText = value; }, style);
      assert.equal((await sample()).affected_inline_provisional, false, style);
    }
    await tag.evaluate(el => { el.style.cssText = ""; el.parentElement.style.opacity = "0"; });
    assert.equal((await sample()).affected_inline_provisional, false, "invisible parent");
    await card.getByRole("listitem").filter({ hasText: "CI speed" }).evaluate(el => el.append(" provisional"));
    assert.equal((await sample()).control_inline_provisional, true, "over-qualified result");
  });
}

async function docTitlesAndCounts() {
  for (const [level, expected] of [["none", "1 matches the filter"], ["bronze", "17 match the filter"]]) {
    await observe(browser, html, "#catalog/Doc?view=cards&level=" + level, 1280, async (page, list) => {
      const title = list.getByRole("link", { name: "Check Implementation", exact: true });
      if (level === "none") {
        await title.waitFor();
        const raw = await page.locator("#seikika-report-data").textContent();
        assert.equal(JSON.parse(raw).entities["doc:docs/check/README.md"].fields.title, "Check Implementation<!-- omit in toc -->");
      }
      await list.getByRole("button", { name: "Grid", exact: true }).click();
      await list.getByRole("table").waitFor();
      assert.ok((await list.locator(".grid-count").innerText()).endsWith(" · " + expected));
      if (level === "none") await title.waitFor();
      const grid = list.locator(".grid-scroll");
      const file = level === "none" ? "README.md" : "CHANGELOG.md";
      const path = level === "none" ? "doc:docs/check/" + file : "doc:" + file;
      const context = grid.getByText(path, { exact: true });
      assert.equal(await context.textContent(), path);
      assert.equal(await context.evaluate((element, name) => {
        const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          const start = node.data.indexOf(name);
          if (start < 0) continue;
          const range = new Range();
          range.setStart(node, start);
          range.setEnd(node, start + name.length);
          return range.getClientRects().length;
        }
        return 0;
      }, file), 1, "Use available space to keep the file name on one line");
      assert.ok(await grid.evaluate(el => el.scrollWidth <= el.clientWidth), "No horizontal scroll at desktop width");
    });
  }
}

async function emptyFilters(width) {
  await observe(browser, html, "#catalog/Doc?view=cards&level=gold", width, async (page, list) => {
    assert.equal(await page.locator(".level-summary").count(), 0, "One scorecard needs no rollup explanation");
    const clear = list.getByRole("button", { name: "Clear filters" });
    await clear.waitFor();
    const status = list.locator(".sk-collection-status");
    assert.equal(await status.innerText(), "0 of 18 docs");
    await list.getByRole("button", { name: "Grid", exact: true }).click();
    const filter = list.locator(".grid-filter-toggle");
    await filter.waitFor();
    assert.equal(await status.innerText(), "0 of 18 docs");
    await filter.click();
    assert.equal(await filter.getAttribute("aria-expanded"), "true");
    await list.getByRole("button", { name: "Cards", exact: true }).click();
    await clear.press("Enter");
    await list.locator(".kind-card").first().waitFor();
    assert.equal(await status.innerText(), "18 docs");
    assert.equal(await list.getByRole("searchbox").evaluate(e => e === document.activeElement), true);
    assert.ok(!page.url().includes("level="));
  });
}

async function explorerColumnMenu(width) {
  await observe(browser, html, "#catalog/Doc?view=cards", width, async page => {
    const explore = page.getByRole("button", { name: "Explore catalog", exact: true }).first();
    await explore.press("Enter");
    const sheet = page.getByRole("dialog", { name: "Explore catalog" });
    await sheet.getByRole("button", { name: "Browse entities" }).click();
    const trigger = sheet.getByRole("button", { name: "Column options for Name" });
    const header = sheet.getByRole("columnheader", { name: /^Name\b/ });

    // A menu behind the drawer can be visible to Playwright but cannot receive a click.
    await trigger.click();
    await page.getByRole("menuitem", { name: "Sort ascending" }).click();
    await header.and(page.locator('[aria-sort="ascending"]')).waitFor();

    await trigger.press("Enter");
    await sheet.getByRole("menu").and(page.locator(":focus")).waitFor();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await header.and(page.locator('[aria-sort="descending"]')).waitFor();

    await trigger.press("Enter");
    await sheet.getByRole("menu").and(page.locator(":focus")).waitFor();
    await page.keyboard.press("Escape");
    await trigger.and(page.locator(":focus")).waitFor();
    await page.keyboard.press("Escape");
    await sheet.waitFor({ state: "hidden" });
    await explore.and(page.locator(":focus")).waitFor();
  });
}

async function privateExplorerSearch() {
  await observe(browser, html, "#catalog/Doc?view=cards", 1280, async page => {
    const open = async () => {
      await page.getByRole("button", { name: "Explore catalog", exact: true }).first().click();
      return page.getByRole("searchbox", { name: "Find in view" });
    };
    const field = await open();
    await field.fill("synthetic-reader-107");
    const kind = page.locator(".explorer-filters select").first();
    await kind.selectOption("Doc");
    const key = await page.evaluate(() => Object.keys(localStorage).find(k => k.startsWith("seikika.explore.v1:") && k.endsWith(".view")));
    assert.ok(key);
    const saved = () => page.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
    assert.equal((await saved()).kind, "Doc");
    assert.ok(!Object.hasOwn(await saved(), "search"));
    // Reopen a saved layout produced before the search was memory-only.
    await page.evaluate(k => {
      const old = JSON.parse(localStorage.getItem(k));
      localStorage.setItem(k, JSON.stringify({ ...old, search: "previous-reader" }));
    }, key);
    await page.reload();
    assert.equal(await (await open()).inputValue(), "");
    assert.equal(await kind.inputValue(), "Doc");
    assert.ok(!Object.hasOwn(await saved(), "search"));
  });
}

try {
  await privateExplorerSearch();
  await docTitlesAndCounts();
  for (const width of [390, 1280]) {
    await explorerColumnMenu(width);
    await qualification(width);
    await emptyFilters(width);
    const facts = await observe(browser, html, "#catalog/Doc?view=cards&level=none", width, search);
    assert.deepEqual(facts, {
      miss_status_zero: true, miss_results: 0, clear_activated: true, query_cleared: true,
      scope_retained: true, restored_ids_exact: true, focus_on_editable_search: true,
    });
  }
  const unreachable = await observe(browser, html, "#catalog/Doc?view=cards&level=none", 1280, async (page, list) => {
    await page.addStyleTag({ content: ".sk-collection .empty + button { display:none }" });
    return search(page, list);
  });
  assert.equal(unreachable.clear_activated, false);
  console.log("Product design checks passed at 390 and 1280 CSS pixels, including fault controls");
} finally {
  await browser.close();
}
