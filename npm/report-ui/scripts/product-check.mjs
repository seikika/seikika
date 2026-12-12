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
    const card = list.locator(".kind-card").filter({ hasText: "workflow:.github/workflows/claude-code-review.yaml" });
    const tag = card.locator(".unassessed-tag");
    const label = card.locator(".kind-card-sc").filter({ hasText: "CI reliability" });
    assert.ok(await label.evaluate(e => e.scrollWidth <= e.clientWidth), "Read the full scorecard name");
    assert.equal(await tag.innerText(), "Provisional · 3 missing check results");
    assert.equal(await card.locator(".lvl.unrun").getAttribute("aria-label"), "level bronze, Provisional · 3 missing check results");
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
    });
  }
}

async function emptyFilters(width) {
  await observe(browser, html, "#catalog/Doc?view=cards&level=gold", width, async (page, list) => {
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

try {
  await docTitlesAndCounts();
  for (const width of [390, 1280]) {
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
