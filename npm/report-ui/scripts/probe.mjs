// Probes every story of a built Storybook at desktop (1280×800) and mobile (390×844), light and
// dark: no script errors, no failed `play` function, no serious or critical axe-core violation (WCAG 2.0–2.2 A and AA, which
// includes target-size), and no sideways scroll at 390 px. Exit 1 on any failure.
//
//   node scripts/probe.mjs storybook-static [--filter openfga] [--out probe.json] [--failures DIR]
//
// A failure names the probe line that threw and Playwright's call log. With --failures (or
// SEIKIKA_PROBE_FAILURES) each failing view also leaves a screenshot there, which CI uploads.
import { createServer } from "node:http";
import { readFileSync, writeFileSync, existsSync, statSync, mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { extname, join, resolve } from "node:path";
import { launchChromium } from "./chromium.mjs";
import assert from "node:assert/strict";
import { showSections } from "./browser-wait.mjs";
import { reviewMapProblems } from "./review-map.mjs";
import { failureDetail } from "./probe-failure.mjs";

const require = createRequire(import.meta.url);
const axeSource = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
const argv = process.argv.slice(2);
const opt = (name) => {
  const i = argv.indexOf("--" + name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const dir = resolve(argv.find((a, i) => !a.startsWith("--") && !(i && argv[i - 1].startsWith("--"))) || "storybook-static");
const filter = opt("filter");
const contractsOnly = argv.includes("--contracts-only");
const failuresDir = opt("failures") ?? process.env.SEIKIKA_PROBE_FAILURES;
if (failuresDir) mkdirSync(failuresDir, { recursive: true });
/** Each journey question has its section, in the template's order; `collapsed` ones fold. */
const journey = (order, folded = []) => async (page) => {
  await page.locator("[data-section]").first().waitFor();
  const sections = await page.locator("[data-section]").evaluateAll(nodes =>
    nodes.map(node => ({ id: node.dataset.section, folded: node.tagName === "DETAILS" })));
  const ids = sections.map(s => s.id);
  assert.deepEqual(ids.filter(id => order.includes(id)), order, `journey sections in order: ${ids.join(", ")}`);
  assert.deepEqual(sections.filter(s => s.folded).map(s => s.id), folded, "collapsed sections fold");
};
/**
 * The standings answer first and say the next step once (D01M9BNT4X901KKGF2ET68K0TXJ): a verdict
 * sentence, rows that start folded and open to a ladder marking the level, no next step in the
 * standings, and the fix list numbered with checks to run first.
 */
async function standingsSayItOnce(page) {
  const good = page.locator('[data-section="good"]');
  assert.match(await good.locator(".rc-verdict").innerText(), /can't be confirmed yet: \d+ checks? didn't run/, "the verdict says why a level is unconfirmed");
  assert.equal(await good.locator("details.rc-row[open]").count(), 0, "every scorecard row starts folded");
  assert.equal(await good.locator(".callout, .rc-next").count(), 0, "the standings leave the next step to next-steps");
  const row = good.locator("details.rc-row").first();
  await row.locator(":scope > summary").click();
  await row.locator('.ladder-rung[data-here]').first().waitFor();
  const steps = page.locator('[data-section="better"] .next-step');
  assert.ok(await steps.count() >= 1, "the fix list has a step");
  assert.equal(await steps.first().getAttribute("data-state"), "unrun", "checks to run come first");
  await row.locator(":scope > summary").click();
}
const namespaces = (page) => page.locator(".namespace-card").evaluateAll(nodes => nodes.map(n => n.dataset.namespace));
const portals = (page, selector) => page.locator(selector).evaluateAll(nodes => nodes.map(n => n.dataset.portal));
const federationPages = JSON.parse(readFileSync(new URL("../fixtures/federation-pages.json", import.meta.url), "utf8"));
const contracts = {
  "pages-catalog-maps--installation-schema": async (page) => {
    const map = page.locator(".schema-map");
    const outgoing = map.locator(".outgoing");
    await outgoing.getByText("installedOn", { exact: false }).waitFor();
    await outgoing.getByText(/Many targets allowed per/).waitFor();
    await outgoing.getByRole("link", { name: "Repository", exact: true }).click();
    await map.locator(".incoming").getByText("installedOn", { exact: false }).waitFor();
    await map.getByRole("link", { name: "Explore all kinds and declarations" }).click();
    const search = map.getByRole("searchbox");
    await search.fill("absent-kind");
    await map.getByText("No kinds match your search.").waitFor();
    await search.fill("installedOn");
    await map.locator(".declarations").getByText("installedOn").waitFor();
    await search.fill("");
    await map.locator(".kind-index").getByRole("link", { name: "Repository", exact: true }).waitFor();
    assert.equal(await map.locator(".kind-index a").count(), 2, "clearing search restores both declared kinds");
  },
  "pages-catalog-maps--workflow-relationships": async (page) => {
    const map = page.locator(".connections");
    const search = map.getByRole("searchbox");
    await search.fill("absent-connection");
    await map.getByRole("button", { name: "Clear search" }).click();
    const action = map.locator(".outgoing").getByRole("link", { name: /auth0\/auth0-ai-pr-analyzer-gh-action/ });
    const origin = page.url();
    await action.click();
    const workflow = map.locator(".incoming").getByRole("link", { name: /Claude Code PR Review/ });
    await workflow.waitFor();
    await page.goBack();
    await action.waitFor();
    assert.equal(page.url(), origin, "Back restores the starting map");
    await map.getByRole("link", { name: "Open record" }).click();
    await page.locator("#report-body").getByRole("heading", { name: "Claude Code PR Review", exact: true }).first().waitFor();
    assert.doesNotMatch(page.url(), /view=map/, "opening the record leaves map mode");
  },
  "pages-seikika-for-seikika--entity": async (page) => {
    await journey(["what", "good", "better", "hotspots", "relate", "code"], [])(page);
    // A tier 2 table: values the core evaluated, each function linked to its line.
    const table = page.locator('[data-section="hotspots"] table');
    await table.waitFor();
    const link = table.locator("tbody a").first();
    assert.match(await link.getAttribute("href") ?? "", /^https:\/\/github\.com\/seikika\/seikika\/blob\/main\/crates\/seikika-cli\/.+#L\d+$/);
    await standingsSayItOnce(page);
  },
  "pages-seikika-for-seikika--entity-improve": journey(["better", "good", "what", "code", "relate", "fields"], ["fields"]),
  "pages-seikika-for-seikika--entity-map": journey(["what", "relate", "code", "good", "better", "fields"], ["fields"]),
  "pages-seikika-for-seikika--entity-relationships": async (page) => {
    const body = page.locator("#report-body");
    const grid = body.locator(".related-collection").filter({ hasText: "53 linked" });
    await grid.getByRole("table", { name: "Field of" }).waitFor();
    await grid.getByRole("button", { name: "Next", exact: true }).click();
    await grid.getByText(/26–50 of 53/).waitFor();
    const pagination = grid.getByRole("spinbutton", { name: "Page of 3" });
    await pagination.fill("3");
    await pagination.press("Enter");
    await grid.getByText(/51–53 of 53/).waitFor();
    const search = grid.getByRole("searchbox");
    await search.fill("field:seikika/Product.title");
    await grid.getByRole("link", { name: "title", exact: true }).click();
    await body.locator('[data-block="fields"] .catalog-relation-field').getByRole("link", { name: "Product", exact: true }).waitFor();
    await page.evaluate(() => { location.hash = "entity/command%3Areport"; });
    // The docs that mention the command: matched by its heading, since the count follows the S4S fixture.
    const docs = body.locator(".related-collection").filter({ has: page.locator("h6", { hasText: /mentions command/i }) });
    await docs.getByRole("searchbox").fill("AGENTS.md");
    await docs.getByRole("link", { name: "AGENTS.md: Working on Seikika", exact: true }).click();
    await body.locator(".related-compact").getByRole("link", { name: "report", exact: true }).waitFor();
    await page.evaluate(() => { location.hash = "entity/scope-spans%3Atelemetry"; });
    const spans = body.locator(".related-collection").filter({ hasText: "2,048 linked" });
    const lastPage = spans.getByRole("spinbutton", { name: "Page of 82" });
    await lastPage.fill("82");
    await lastPage.press("Enter");
    await spans.getByRole("link", { name: "Span 2048", exact: true }).waitFor();
    assert.equal(await spans.locator("tbody a").count(), 23);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  },
  // The ejected page: the extension's shadow root holds one native slot per section, in the
  // page's order, and each section the host drew is assigned to the slot of its own id.
  "pages-seikika-for-seikika--entity-ejected": async (page) => {
    const host = page.locator('[data-catalog-extension="story/crate-page"]');
    await host.waitFor();
    await page.waitForFunction(() => document.querySelector('[data-catalog-extension="story/crate-page"]')?.shadowRoot?.querySelector("slot"));
    const placed = await host.evaluate(node => {
      const slots = [...node.shadowRoot.querySelectorAll("slot")];
      return {
        slots: slots.map(slot => slot.name),
        assigned: slots.flatMap(slot => slot.assignedElements().map(el => [slot.name, el.dataset.section])),
      };
    });
    assert.deepEqual(placed.slots, ["what", "good", "better", "hotspots", "relate", "code", "act", "fields"], "one slot per section, in order");
    assert.ok(placed.assigned.length >= 5, `sections are slotted: ${JSON.stringify(placed.assigned)}`);
    for (const [slot, section] of placed.assigned) assert.equal(section, slot, "each section is in its own slot");
  },
  // Federated pages (entity-pages.md §8.1): what each level of federation must tell its reader.
  "pages-federation--shared-term": async page => {
    await page.getByRole("heading",{name:"go test",exact:true}).waitFor();
    assert.match(await page.locator(".example").innerText(),/Runs package tests/);
  },
  "pages-federation--sources": async page => {
    await page.getByRole("link",{name:"Compare · Garden"}).press("Enter");
    // Both routes share the search box. Wait for the first selection before
    // typing, or search can replace the previous route during hash navigation.
    await page.getByRole("heading",{name:"Choose a second publication"}).waitFor();
    await page.locator(".fd-selection").getByText("Garden",{exact:true}).waitFor();
    const search = page.getByRole("textbox",{name:"Search sources or revisions"});
    await search.fill("harbor");
    await page.getByRole("status").filter({hasText:/^1 of .*sources/}).waitFor();
    await page.getByRole("link",{name:"Compare with this publication · Harbor"}).press("Enter");
    await page.getByRole("heading",{name:"Compare publications"}).waitFor();
    assert.equal(await page.locator(".comparison").count(),2);
  },
  "pages-federation--source": async page => {
    assert.match(await page.locator("[data-publication]").innerText(),/Commit ab21ce70/);
    await page.getByRole("link",{name:"Compare with another publication"}).waitFor();
  },
  "pages-federation--practices": async page => {
    await page.getByRole("link",{name:"Compare two publications →"}).waitFor();
    const row = await page.locator(".fd-question").filter({hasText:"Publish test instructions"}).innerText();
    assert.match(row,/2 passed/);
    for (const state of ["1 failed","1 unknown","1 not evaluated"]) assert.ok(row.includes(state),state);
  },
  "pages-federation--compared-sources": async page => {
    assert.match(await page.locator(".pair .caution").innerText(),/Stale at Community services.*2026-10-01/);
    await page.locator(".pair .caution summary").press("Enter");
    assert.match(await page.locator(".pair .caution").innerText(),/Accepted · 2026-11-02/);
    assert.match(await page.locator(".outcomes").innerText(),/1 passed for Garden and skipped for Harbor/);
    const shared = page.locator(".comparison").filter({hasText:"Publish test instructions"});
    assert.match(await shared.innerText(),/1 passed[\s\S]*1 not evaluated/);
    const [left,right] = await shared.locator(".cell").evaluateAll(cells => cells.map(cell => cell.getBoundingClientRect()));
    assert.equal(left.top,right.top,"both publications stay on the same row");
    assert.ok(left.right <= right.left,"the two columns never overlap");
    await page.locator(".comparison").filter({hasText:"No result published"}).click();
    await page.getByText(/No result published for this definition/).waitFor();
    await page.getByRole("link",{name:/Back to comparison/}).click();
    await shared.waitFor();
  },
  "pages-federation--compared-evidence": async page => {
    assert.match(await page.locator(".glance .caution").innerText(),/Stale at Community services/);
    const detail = page.locator(".pair .evidence");
    assert.match(await detail.innerText(),/README.md/);
    assert.match(await detail.innerText(),/skipped this check/);
    assert.equal(await detail.getByRole("link",{name:/Read the published rule/}).count(),2);
  },
  "pages-federation--missing-source": async page => {
    await page.getByRole("heading",{name:"Comparison unavailable"}).waitFor();
    assert.equal(await page.locator(".comparison,.fd-question").count(),0);
  },
  "pages-federation--leaf-portal": async (page) => {
    await page.locator(".namespace-card").first().waitFor();
    assert.deepEqual(await namespaces(page), ["design", "ci"], "commerce's namespaces.order");
    await page.getByText("(bar set by ci-platform)").first().waitFor();
  },
  "pages-federation--horizontal-portal": async (page) => {
    await page.locator(".namespace-card").first().waitFor();
    assert.equal((await namespaces(page))[0], "ci", "ci-platform's focus comes first");
  },
  "pages-federation--parent-view": async (page) => {
    await page.locator(".entity-sources").waitFor();
    assert.deepEqual(await portals(page, ".entity-sources li"), ["enterprise", "ci-platform", "commerce", "design-system"]);
    await page.getByText("Every source that measures it gives the same level.").waitFor();
    await page.getByText("term steward").first().waitFor();
  },
  "pages-federation--aliased-kind": async (page) => {
    await page.getByText("kumo calls it a Workload.").waitFor();
    await page.locator('.facet[data-portal="kumo"]').waitFor();
    await page.locator('.entity-findings [data-code="term.steward"]').waitFor();
    await page.getByText("reported by team kumo").first().waitFor();
  },
  "pages-federation--distinct-terms": async (page) => {
    await page.getByText(/This is ui-kit's Component\./).waitFor();
    await page.locator('.entity-findings [data-code="term.near"]').waitFor();
  },
  // Structural, not a text search: the design-system scorecard shares its name with the hidden portal.
  "pages-federation--restricted-viewer": async (page) => {
    await page.locator(".entity-sources").waitFor();
    const named = await page.locator("[data-portal]").evaluateAll(nodes => nodes.map(n => n.dataset.portal));
    assert.ok(!named.includes("design-system"), `no source names the hidden portal: ${named.join(", ")}`);
  },
  "pages-federation--every-page": async (page) => {
    const expected = Object.values(federationPages).flatMap(portals => Object.values(portals))
      .reduce((n, report) => n + Object.keys(report.views).length, 0);
    await page.locator(".federated-page").first().waitFor();
    const pages = await page.locator(".federated-page").evaluateAll(nodes => nodes.map(n => ({
      page: n.dataset.page, sections: n.querySelectorAll("[data-section]").length, errors: n.querySelectorAll(".block-error").length,
    })));
    assert.equal(pages.length, expected, "a page per listed entity");
    assert.deepEqual(pages.filter(p => !p.sections || p.errors).map(p => p.page), [], "every page has sections and no block error");
  },
  "start-here--review-map": async (page) => {
    const journeys = page.getByRole("navigation", { name: "Review journeys" });
    const assessment = journeys.getByRole("link", { name: /Examine an assessment/ });
    await assessment.focus();
    await page.keyboard.press("Enter");
    assert.equal(await page.evaluate(() => document.activeElement?.id), "review-journey-4");
    await page.getByRole("heading", { name: "Examine an assessment" }).waitFor();
    // Reviewers see the map inside Storybook, where a link that leaves the canvas loses their place.
    const around = await page.context().newPage();
    await around.goto(base + "/");
    const map = around.frameLocator("#storybook-preview-iframe");
    await map.getByRole("link", { name: /Examine an assessment/ }).press("Enter");
    await map.locator("#review-journey-4:focus").waitFor();
    assert.equal(new URL(around.url()).searchParams.get("path"), "/story/start-here--review-map");
    await map.getByRole("link", { name: /Decide on a request/ }).press("Enter");
    await map.locator("#review-journey-10:focus").waitFor();
    // The previews load after the jump, and none of them may take the focus.
    await around.waitForTimeout(3000);
    assert.equal(await map.locator("#review-journey-10:focus").count(), 1, "a preview took the keyboard focus");
    await around.close();
    const links = page.getByRole("link", { name: /^Open interactive story:/ });
    const labels = await links.evaluateAll(nodes => nodes.map(node => node.getAttribute("aria-label")));
    assert.ok(labels.length > 0, "The review map offers story links");
    assert.equal(new Set(labels).size, labels.length, "Scenario links have distinct accessible names");
    const expected = reviewMap.flatMap(section => section.scenarios).map(scenario => ({
      label: `Open interactive story: ${scenario.name}`,
      path: `/story/${scenario.id}`,
    }));
    const actual = await links.evaluateAll(nodes => nodes.map(node => ({
      label: node.getAttribute("aria-label"),
      path: new URL(node.href).searchParams.get("path"),
    })));
    assert.deepEqual(actual, expected, "Every scenario links to its declared story");
    await links.first().click();
    await page.waitForURL(url => url.searchParams.get("path") === "/story/hosted-portal--home");
  },
  "start-here--assessment-at-two-widths": async (page) => {
    for (const title of ["Wide viewport assessment", "Narrow viewport · up to 390px assessment"]) {
      const frame = page.frameLocator(`iframe[title="${title}"]`);
      await frame.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
      await frame.getByText("Suggested change").first().waitFor();
    }
  },
  // The probe does not see a play function fail, so these check where each play ends.
  "hosted-portal--create-service-conditions": async (page) => {
    const where = page.getByRole("group", { name: "Where it runs" });
    await page.waitForFunction(() => [...document.querySelectorAll("input")].some(input => input.value === "acme-ledger"));
    assert.equal(await where.getByLabel("AWS account").count(), 0, "a field of the other cloud is hidden");
    assert.equal(await where.getByLabel("Region").inputValue(), "europe-west1");
    await where.getByLabel("Cloud (required)").selectOption({ label: "Amazon Web Services" });
    assert.equal(await where.getByLabel("AWS account").inputValue(), "123456789012", "the typed value comes back");
    await page.getByRole("group", { name: "Resilience" }).waitFor();
  },
  "hosted-portal--create-service-problems": async (page) => {
    const invalid = page.locator('[aria-invalid="true"]');
    await invalid.nth(2).waitFor();
    assert.deepEqual(await invalid.evaluateAll(nodes => nodes.map(node => node.getAttribute("aria-describedby").split(" ")
      .every(id => document.getElementById(id)))), [true, true, true], "each problem is connected to its field");
  },
  "hosted-portal--create-service-done": async (page) => {
    await page.getByRole("link", { name: "Open the repository" }).waitFor();
    assert.equal(await page.getByRole("link", { name: /git@/ }).count(), 0, "only a web address is a link");
  },
  "hosted-portal--home-without-scorecards": async (page) => {
    const body = page.locator("#report-body");
    await body.getByRole("heading", { name: "What your teams own" }).waitFor();
    assert.deepEqual(await body.locator("tbody a").allTextContents(), ["Importer", "Ledger"]);
    assert.equal(await body.getByText("No campaigns or scorecards", { exact: false }).count(), 0, "no verdict where nothing is rated");
    // The reader finds an entity by typing its name, with the keyboard alone.
    const search = page.getByRole("combobox", { name: "Search", exact: true });
    await search.fill("ledg");
    await page.getByRole("option", { name: /^Ledger Component/ }).waitFor();
    await search.press("ArrowDown");
    assert.equal(await search.getAttribute("aria-activedescendant"), "portal-suggestion-0");
    await search.press("Escape");
    assert.equal(await search.getAttribute("aria-expanded"), "false");
    const account = page.getByRole("button", { name: /^Account:/ });
    await account.click();
    await page.getByRole("radio", { name: "Dark" }).check();
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    await page.getByRole("radio", { name: "Same as device" }).check();
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), undefined);
    await page.keyboard.press("Escape");
    assert.equal(await account.getAttribute("aria-expanded"), "false");
  },
  "hosted-portal--entity-with-missing-references": async (page) => {
    const notice = page.getByRole("note").filter({ hasText: "not in the catalog" });
    await notice.waitFor();
    assert.deepEqual(await notice.locator("li").allTextContents(), ["Owner: group:gone", "Depends on: resource:mainframe"]);
  },
  "hosted-portal--home-in-good-order": async (page) => {
    await page.getByText("What your teams own was last read from its sources").waitFor();
  },
  "hosted-portal--component-cards": async (page) => {
    const first = page.locator(".kind-cards > *").first();
    await first.waitFor();
    const { height } = page.viewportSize();
    const { y } = await first.boundingBox();
    assert(y < height, `the first component starts ${Math.round(y - height)} px below the first screen`);
  },
  "hosted-portal--component-list": async (page) => {
    // A phone keeps the filters behind one button, so that the list starts on the first screen.
    if (page.viewportSize().width <= 600) await page.getByRole("button", { name: "Filters", exact: true }).click();
    await page.getByRole("combobox", { name: "Lifecycle" }).selectOption("deprecated");
    await page.getByRole("link", { name: "Importer" }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Ledger" }).count(), 0);
  },
  "hosted-portal--entity-details-different-snapshot": async (page) => {
    // Pressing Refresh leads here for a moment. A button that went away would lose the keyboard focus.
    await page.getByRole("button", { name: "Refresh", exact: true }).waitFor();
    await page.getByText("The catalog changed since this page was loaded. Update it to see connector freshness and action access.").waitFor();
    await page.getByRole("button", { name: "Update portal data for details" }).waitFor();
    assert.equal(await page.getByText("Where this was read from, and what you can request", { exact: true }).count(), 0);
  },
  "hosted-portal--announcement-banner": async (page) => {
    await page.getByRole("complementary", { name: "Announcement" }).getByRole("button", { name: "Dismiss" }).click();
    await page.getByRole("complementary", { name: "Announcement" }).waitFor({ state: "detached" });
    await page.locator("#report-body:focus").waitFor();
  },
  "hosted-portal--entity-tool-panels": async (page) => {
    await page.getByText("The tool refused the portal's token").waitFor();
    await page.getByText("older than it should be").waitFor();
    const again = page.getByRole("button", { name: "Read again: Builds" });
    await again.click();
    await page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Read again: Builds" && !document.activeElement.disabled);
  },
  "hosted-portal--entity-tool-panels-unavailable": async (page) => {
    await page.getByRole("button", { name: "Retry tool panels" }).click();
    await page.getByRole("heading", { name: "Builds" }).waitFor();
    await page.locator("#report-body:focus").waitFor();
  },
  "hosted-portal--documentation-page": async (page) => {
    await page.getByRole("heading", { name: "Restart the service" }).waitFor();
    await page.getByText("Owned by").waitFor();
    await page.locator(".docs-contents").waitFor();
    await page.getByText("Tell the payments team before you restart during the day.").waitFor();
  },
  "hosted-portal--action-run-timed-out": async (page) => {
    await page.getByText("The work may still finish.").first().waitFor();
  },
  "hosted-portal--tech-radar": async (page) => {
    await page.getByRole("link", { name: "Perl" }).waitFor();
    await page.getByText("moved out").waitFor();
    await page.getByRole("link", { name: "Perl" }).press("Enter");
    await page.getByText("Do not start new work with it.").first().waitFor();
  },
  "hosted-portal--notifications": async (page) => {
    await page.getByRole("button", { name: "Mark all as read" }).click();
    await page.getByRole("button", { name: "Mark all as read" }).waitFor({ state: "detached" });
    await page.locator("#notifications-heading:focus").waitFor();
  },
  "hosted-portal--notifications-unavailable": async (page) => {
    await page.getByRole("button", { name: "Retry" }).click();
    // The inbox still does not answer, so the reader stays at the button.
    await page.getByRole("button", { name: "Retry" }).and(page.locator(":focus")).waitFor();
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: /^Mark as read/ }).first().waitFor();
    assert.notEqual(await page.evaluate(() => document.activeElement?.tagName), "BODY", "the focus stays in the page after the inbox answers");
  },
  "hosted-portal--announcement-form": async (page) => {
    await page.getByLabel("Title").fill("Payments moves on Sunday");
    await page.getByRole("button", { name: "Announce" }).click();
    await page.getByRole("button", { name: /^Mark as/ }).first().waitFor();
    assert.notEqual(await page.evaluate(() => document.activeElement?.tagName), "BODY", "the focus stays in the page after announcing");
  },
  "hosted-portal--action-home": async (page) => {
    await page.getByText("In order", { exact: true }).or(page.locator(".portal-attention-list")).first().waitFor();
    assert.equal(await page.getByRole("heading", { name: "You are waiting for" }).count(), 0, "a finished request is not waiting");
  },
  "hosted-portal--entity-details-unavailable": async (page) => {
    await page.getByText("Connector freshness and action access could not be loaded.").waitFor();
    await page.getByRole("button", { name: "Retry connector details" }).click();
    await page.getByText("Where this was read from, and what you can request", { exact: true }).waitFor();
    assert.equal(await page.getByText("Connector freshness and action access could not be loaded.").count(), 0);
    assert(await page.locator(".portal-entity-tools:focus").count(), "focus continues at the details that replaced the button");
  },
  "hosted-portal--entity-ownership-restricted": async (page) => {
    await page.getByText("Ownership explanation is restricted for your account. Contact your portal operator if you need access.").waitFor();
    assert.equal(await page.getByRole("button", { name: "Retry ownership explanation" }).count(), 0);
    await page.getByText("Where this was read from, and what you can request", { exact: true }).waitFor();
  },
  "hosted-portal--action-run-verified": async (page) => {
    await page.getByText("Target condition observed", { exact: true }).waitFor();
    const headings = await page.locator(".action-run-view h3").allTextContents();
    assert.deepEqual(headings.slice(0, 2), ["Verification evidence", "Requested changes"]);
  },
  "hosted-portal--action-run-proposed": async (page) => {
    const proposal = page.getByRole("link", { name: "Open change proposal" });
    await proposal.waitFor();
    assert.equal(await proposal.getAttribute("href"), "https://forge.example.test/platform/payments/pull/17");
    assert.equal(await page.getByRole("link", { name: "Open workflow run" }).count(), 1);
    assert.equal(await page.getByRole("link", { name: "Open pipeline" }).count(), 0);
    assert.equal(await page.getByRole("link", { name: "Run history" }).getAttribute("href"), "#actions?view=runs&entity=service%3Acheckout&run_target=portal%3Apayments");
    assert.equal(await page.getByRole("link", { name: "Available actions" }).getAttribute("href"), "#actions?entity=service%3Acheckout");
  },
  "hosted-portal--action-cancel-delegated-run": async (page) => {
    await page.getByRole("button", { name: "Confirm cancellation" }).waitFor();
    await page.getByText("Check the target and any external workflow or proposal. It can continue after the portal records cancellation.").waitFor();
  },
  "hosted-portal--action-dispatch-uncertain": async (page) => {
    // The story sends two requests, and the portal cannot confirm the second.
    await page.getByRole("alert").getByText(/may have been submitted.*Contact your portal operator/).waitFor();
    const history = page.getByRole("link", { name: "Check recent runs for this target" });
    await history.waitFor();
    assert.equal(await page.getByText("run:demo", { exact: true }).count(), 0);
    assert.equal(await page.getByRole("button", { name: "Check run status" }).count(), 0);
    assert.equal(await page.getByRole("button", { name: "Submit for approval" }).count(), 0);
    await history.press("Enter");
    const runs = page.locator(".action-run-view");
    await runs.getByRole("heading", { name: "Run history", exact: true }).waitFor();
    await runs.getByText("Run target · service:checkout", { exact: true }).waitFor();
  },
  "hosted-portal--scoped-search-changed": async (page) => {
    await page.getByText("Search results changed", { exact: true }).waitFor();
    await page.getByText("The catalog changed while results were loading. Retry the search for a consistent snapshot.").waitFor();
    assert.equal(await page.getByText("Unable to connect", { exact: true }).count(), 0);
    await page.getByRole("button", { name: "Retry" }).click();
    await page.getByRole("region", { name: "Search results" }).getByText("Checkout", { exact: true }).waitFor();
  },
  "hosted-portal--scoped-search-invalid-cursor": async (page) => {
    await page.getByText("Search could not finish", { exact: true }).waitFor();
    await page.getByText("The catalog returned an invalid continuation. Retry, or contact your portal operator if the problem persists.").waitFor();
    assert.equal(await page.getByText("Unable to connect", { exact: true }).count(), 0);
    await page.getByRole("button", { name: "Retry" }).click();
    await page.getByRole("region", { name: "Search results" }).getByText("Checkout", { exact: true }).waitFor();
  },
  "hosted-portal--tokens-only": async (page) => {
    const alert = page.getByRole("alert");
    await alert.getByText("This portal cannot be opened in a browser yet", { exact: true }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Sign in", exact: true }).count(), 0);
  },
  "hosted-portal--session-expired": async (page) => {
    const alert = page.getByRole("alert");
    await alert.getByText("Sign in to continue", { exact: true }).waitFor();
    assert.equal(await alert.getByRole("link", { name: "Sign in", exact: true }).getAttribute("href"), "/report");
    assert.equal(await alert.getByRole("button", { name: "Retry" }).count(), 0);
    assert.doesNotMatch(await alert.innerText(), /\?as=/);
  },
  "hosted-portal--connection-lost": async (page) => {
    await page.getByText("Unable to connect", { exact: true }).waitFor();
    const retry = page.getByRole("button", { name: "Retry" });
    await retry.focus();
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { name: "Acme portal" }).waitFor();
  },
  "hosted-portal--operations-forbidden": async (page) => {
    await page.getByText("Your account does not have access to this view. Contact your portal operator if you need access.").waitFor();
    assert.equal(await page.getByRole("button", { name: "Retry" }).count(), 0);
  },
  "hosted-portal--operations-unavailable": async (page) => {
    await page.getByRole("heading", { name: "Operations", exact: true }).waitFor();
    await page.getByRole("button", { name: "Retry" }).click();
    await page.getByText("No problems found").waitFor();
    assert.equal(await page.evaluate(() => document.activeElement?.id), "report-body", "focus continues at the content that replaced the button");
    await page.reload();
    await page.getByText("Operations unavailable", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Retry" }).waitFor();
  },
  "design-system-components-cascade-select--keyboard": async (page) => {
    const trigger = page.getByRole("combobox", { name: "Location" });
    await trigger.focus();
    await page.keyboard.press("ArrowDown");
    await page.getByRole("listbox", { name: "Location" }).waitFor();
    await page.getByRole("option", { name: "North America" }).waitFor();
    await page.keyboard.press("ArrowRight");
    await page.getByRole("option", { name: "Canada" }).waitFor();
    await page.keyboard.press("Enter");
    await page.getByText("Selected North America / Canada").waitFor();
  },
  "design-system-components-data-grid--service-catalog": async (page) => {
    // A collapsed group names its size and summarises each column it does not group by.
    const group = page.getByRole("button", { name: "Service 5 entities" });
    assert.equal(await group.getAttribute("aria-expanded"), "false");
    await page.getByText("avg 3", { exact: true }).waitFor();
    assert.equal(await page.locator(".grid-agg .sk-sr").first().textContent(), "Owner: Payments 3 of 5, Commerce 1 of 5, Unassigned 1 of 5");
    await group.click();
    assert.equal(await group.getAttribute("aria-expanded"), "true");
    // Column settings open over the table from the right of the toolbar, and Escape closes them.
    const toggle = page.getByRole("button", { name: "Columns" });
    await toggle.click();
    const panel = page.getByRole("dialog", { name: "Columns" });
    await panel.getByRole("checkbox", { name: "Tier" }).waitFor();
    const [button, box] = await Promise.all([toggle.boundingBox(), panel.boundingBox()]);
    assert.ok(Math.abs(button.x + button.width - (box.x + box.width)) < 2, "the panel aligns with the trigger's right edge");
    await page.keyboard.press("Escape");
    await panel.waitFor({ state: "hidden" });
  },
  "design-system-components-cascade-select--disabled-options": async (page) => {
    const closed = page.getByRole("option", { name: "Closed" });
    assert.equal(await closed.getAttribute("aria-disabled"), "true");
    // Playwright skips an aria-disabled option. Force the click to show it does not select.
    await closed.click({ force: true });
    await page.getByText("Selected nothing").waitFor();
    await page.getByRole("option", { name: "Open" }).click();
    await page.getByText("Selected Open").waitFor();
  },
  "pages-relationships--team-ownership": async page => {
    const child = 'child:["division","payments"]';
    // Wide screens keep the scope tree in the rail; narrow ones open it in a sheet from the Scope button.
    const scopeTree = async () => {
      await page.locator(".report-scope").waitFor();
      const button = page.locator(".report-scope-button");
      const tree = page.getByRole("tree", { name: "Scope" });
      if (await button.count() && !await tree.isVisible()) await button.press("Enter");
      return tree;
    };
    const closeScope = async () => {
      if (await page.getByRole("dialog", { name: "Scope" }).count()) await page.keyboard.press("Escape");
    };
    const pick = async value => (await scopeTree()).locator(`[data-value='${value}']:is([role="button"], [role="treeitem"]:not([aria-expanded]))`).click();
    const selected = async value => { await (await scopeTree()).locator(`[aria-selected="true"][data-value='${value}']`).waitFor(); await closeScope(); };
    await page.getByRole("link", { name: "Engineering › Commerce › Payments" }).waitFor();
    const openExplorer = async () => {
      const explore = page.getByRole("button", { name: /^Explore federation/ });
      if (await explore.getAttribute("aria-expanded") !== "true") await explore.press("Enter");
      return page.getByRole("dialog", { name: /^Explore federation/ });
    };
    let sheet = await openExplorer();
    await sheet.getByRole("button", { name: "Browse entities" }).click();
    await sheet.getByRole("button", { name: "Reset view" }).click();
    await page.keyboard.press("Escape");
    await sheet.waitFor({ state: "hidden" });
    await pick(child);
    await selected(child);
    sheet = await openExplorer();
    await sheet.getByRole("combobox", { name: "Kind", exact: true }).selectOption("Assessment");
    await sheet.getByRole("combobox", { name: "Add grouping" }).selectOption("field:assessorName");
    const filter = sheet.getByRole("combobox", { name: "Filter by" });
    await filter.click();
    await page.getByRole("option", { name: "assessorName", exact: true }).click();
    await page.getByRole("option", { name: "is", exact: true }).click();
    await page.getByRole("option", { name: "Ada", exact: true }).click();
    await sheet.getByRole("button", { name: "Remove filter field:assessorName" }).waitFor();
    // A group's disclosure names its value, then its size (DataGrid's group-count pill).
    await sheet.getByRole("button", { name: /^Assessment \d/ }).press("Space");
    await sheet.getByRole("button", { name: /^Ada \d/ }).waitFor();
    await sheet.getByRole("img", { name: /0, 0, 0, 0, 1, 0, 1/ }).first().waitFor();
    await page.keyboard.press("Escape");
    await sheet.waitFor({ state: "hidden" });
    await showSections(page);
    await page.getByRole("tab", { name: /Catalog/ }).click();
    await page.reload();
    await selected(child);
    sheet = await openExplorer();
    await sheet.getByRole("button", { name: "Remove grouping assessorName" }).waitFor();
    await sheet.getByRole("button", { name: "Relationships", exact: true }).click();
    await sheet.getByRole("combobox", { name: "Relationship", exact: true }).selectOption("ownedBy");
    await sheet.getByRole("link", { name: "service:checkout", exact: true }).click();
    await sheet.waitFor({ state: "hidden" });
    const body = page.locator("#report-body");
    await body.locator('.catalog-field a[href$="team%3Aplatform"]').click();
    await body.locator(".related-direction").getByRole("heading", { name: "Incoming" }).waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    return [];
  },
  "hosted-portal--meta-scorecard": async (page) => {
    const body = page.locator("#report-body");
    await body.getByText("Filter with an expression", { exact: true }).waitFor();
    await body.locator('#kind-list a[href="#scorecard/readiness"]').click();
    await body.getByRole("heading", { name: "Production readiness", exact: true }).waitFor();
    await body.getByRole("button", { name: "Refresh", exact: true }).waitFor();
    assert.equal(await body.locator(".report-catalog-details .asof code").textContent(), "demo-1");
    // Campaigns have one home: the catalog's list of them opens the campaigns page.
    await page.evaluate(() => { location.hash = "catalog/Campaign"; });
    await page.waitForURL(url => url.hash === "#campaigns");
    await body.locator('a[href="#campaign/production"]').first().click();
    await body.getByRole("link", { name: /^All (meta-standard )?campaigns$/ }).click();
    await page.waitForURL(url => url.hash.startsWith("#campaigns"));
    await body.locator('a[href="#campaign/production"]').first().waitFor();
    assert.equal(await body.getByText("Filter with an expression", { exact: true }).count(), 0);
  },
  "states-no-data-yet--overview": async page => {
    const body = page.locator("#report-body");
    assert.equal(await body.locator("h2").first().innerText(), "Not scored yet");
    assert.equal(await body.locator(".briefing").count(), 0);
  },
  "pages-openfga--software-guide": async page => {
    const guide = page.locator(".guide");
    assert.match(await guide.innerText(), /493 files in the language inventory/);
    await guide.getByRole("link",{name:/All 2 units/}).click();
    await guide.getByText(/Unit totals include tracked files across languages/).waitFor();
    assert.doesNotMatch(await guide.innerText(),/0 distinct paths/);
    await guide.getByRole("link",{name:"Reset filters"}).click();
    await guide.getByRole("textbox").fill("check");
    await guide.getByRole("button", {name:"Search",exact:true}).click();
    await guide.getByText("docs/check/README.md",{exact:true}).waitFor();
    await guide.getByText("internal/graph/check.go",{exact:true}).waitFor();
  },
  "pages-seikika-for-seikika--quality-of-standards": async page => {
    const review = page.locator(".quality");
    await review.getByRole("textbox").fill("cites-sources");
    await review.getByRole("button",{name:"Search",exact:true}).click();
    await review.getByRole("link",{name:/maintainer-docs\/cites-sources/}).click();
    const article = review.getByRole("article");
    await article.waitFor();
    assert.match(await article.innerText(), /no expectation pins maintainer-docs\/cites-sources == 'pass'/);
    assert.match(await article.innerText(), /10 of 11 checks passed/);
    await article.getByRole("button",{name:"Share finding"}).click();
    const drawer = page.getByRole("dialog",{name:"Share finding"});
    const link = await drawer.getByLabel("View link").inputValue();
    assert.match(link,/role=meta/);
    assert.match(link,/rule=pins-both-outcomes/);
    assert.match(link,/entity=.*cites-sources&edition=[a-f0-9]{64}/);
  },
  "pages-seikika-for-seikika--action-definitions": async page => {
    assert.match(await page.locator(".report-actions").innerText(), /No action can be submitted/);
    assert.equal(await page.locator(".report-actions button").count(),0);
  },
  "pages-openfga--check-map": async page => {
    const first = page.locator(".outcomes tbody tr").first();
    assert.match(await first.innerText(), /CI security/);
    await first.getByRole("link", { name: "CI security · Failed 28" }).waitFor();
    const input = page.getByLabel("Find a scorecard or rule");
    const original = page.viewportSize();
    await page.setViewportSize({width:320, height:844});
    await input.fill("Pinned to SHA");
    const clear = page.getByRole("button", {name:"Clear search"});
    await clear.waitFor();
    assert.equal(await page.locator(".outcomes").getByRole("row").filter({hasText:"CI security"}).count(),1);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),0);
    await clear.click();
    assert.ok(await input.evaluate(el => el === document.activeElement));
    await page.setViewportSize(original);
  },
  "pages-openfga--check-evidence": async page => {
    const branch = page.locator(".branch");
    assert.match(await branch.innerText(), /How to fix it/);
    assert.equal(await branch.locator("li").count(), 2);
    const release = branch.locator("li").filter({ hasText:"release.yaml" });
    assert.match(await branch.innerText(), /2 of 11 entities failed/);
    await release.getByRole("button",{name:"Share finding"}).click();
    const address = await page.getByLabel("View link").inputValue();
    const target = new URL(address, page.url());
    assert.match(target.hash, /entity=.*release.yaml&edition=[a-f0-9]{64}$/);
    await page.keyboard.press("Escape");
    await page.evaluate(hash => { location.hash = hash; }, target.hash);
    const back = branch.getByRole("link",{name:/Back to all 2 entities/});
    await back.waitFor();
    assert.equal(await branch.locator("li").count(), 1);
    const id = branch.locator("li details");
    await id.locator("summary").filter({ hasText: "Entity ID" }).press("Enter");
    await id.locator("code").waitFor();
    assert.equal(await id.locator("code").innerText(), "workflow:.github/workflows/release.yaml");
    await page.evaluate(hash => { location.hash = hash; }, target.hash.replace(/edition=.*/, "edition=wrong"));
    await page.getByText("Different report data",{exact:true}).waitFor();
    assert.equal(await branch.count(),0);
    await page.evaluate(hash => { location.hash = hash; }, target.hash);
    await back.click();
    await branch.locator("li").nth(1).waitFor();
  },
  "pages-seikika-for-seikika--check-evidence": async page => {
    assert.match(await page.locator(".tree").innerText(), /11–20 of 231/);
  },
  "pages-openfga--filtered-scorecard": async page => {
    await page.locator(".chip-filter").filter({ hasText: "pinned-to-sha" }).waitFor();
    const tab = key => page.locator('[data-standard-tab="' + key + '"]');
    await tab("definition").click();
    await page.getByText(/A reference alone/).waitFor();
    // The longest recommendation previously enlarged the entire grid in wider system fonts.
    await page.addStyleTag({ content: "#report-body .entity-definition-rules * { font-family: monospace !important }" });
    await page.locator(".entity-definition-rules").first().waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), 0);
    await tab("quality").click();
    await page.getByRole("heading", {name:"Quality of this scorecard"}).waitFor();
    await tab("results").click();
    await page.locator(".chip-filter").filter({ hasText: "pinned-to-sha" }).waitFor();
  },
  "pages-seikika-for-seikika--security-quality": async page => {
    const review = page.locator(".standard-views .review");
    await review.getByText("least-privilege-token",{exact:true}).first().waitFor();
    for (const name of ["Every rule tested","Fixtures reach every level","No open findings","Passes review"]) {
      const jump = review.getByRole("button",{name:"Failed · "+name,exact:true});
      await jump.click();
      assert.equal(await page.evaluate(() => document.activeElement?.parentElement?.id),await jump.getAttribute("aria-controls"));
    }
    assert.equal(await review.getByRole("link",{name:/Assessment with matching criteria/}).count(),2);
    assert.match(await review.innerText(),/same 3 items/);
    for (const passed of await review.locator("summary").filter({hasText:"Passed checks"}).all()) {
      assert.equal(await passed.evaluate(el => el.parentElement.open),false);
    }
    const source = review.getByRole("link",{name:/Read assessment · scorecard-quality/});
    assert.equal(await source.count(),1,"two published edges refer to one assessment");
    await source.click();
    await page.locator("#report-body").getByText(/one-concern/).first().waitFor({state:"attached"});
    assert.ok(decodeURIComponent(new URL(page.url()).hash).includes("assessment:scorecard-quality/scorecard:seikika/maintainer-ci-security"));
    const subject = page.locator(".assessment-subject");
    assert.match(await subject.innerText(),/2 of 7 rules without test expectations. No fixture reaches gold/);
    assert.equal(await subject.getByText("Tested",{exact:true}).isVisible(),false);
    const verdict = await page.locator(".assessment-judgement .assessment-verdict").first().boundingBox();
    assert.ok(verdict && verdict.y + verdict.height <= page.viewportSize().height,"verdict visible before scrolling");
    assert.match(await page.locator(".assessment-review-summary").innerText(),/This snapshot does not establish/);
    await subject.getByRole("link",{name:"Review scorecard quality"}).click();
    await review.getByRole("button",{name:"Every rule tested"}).waitFor();
  },
  "pages-openfga--pinning-results": async page => {
    const list = page.locator(".rule-outcome-row");
    assert.equal(await list.count(),2);
    assert.match(await list.first().innerText(),/@main at line 18/);
    assert.equal(await list.last().locator("small").count(),2);
    const result = await list.first().boundingBox();
    const explanation = await page.getByRole("heading",{name:"How it is decided"}).boundingBox();
    assert.ok(result.y < explanation.y);
  },
  "pages-openfga--incomplete-checks": async page => {
    const rows = await page.locator(".tally").allTextContents();
    assert.ok(rows.some(t => t.includes("not run")));
    assert.ok(!rows.some(t => t.includes("all pass") && t.includes("not run")));
  },
  "pages-seikika-for-seikika--overview": async (page) => {
    await page.locator(".briefing").getByText("10,293 of 11,405").waitFor();
    await page.getByText(/10 of 13 scorecards of the repository at silver or above/).waitFor();
    await page.getByText(/meta-standard checks passed/).waitFor();
    // The inventory remains searchable below the brief: each kind names its first members, and a search narrows them.
    const body = page.locator("#report-body");
    await body.getByRole("heading", { name: "Inventory", exact: true }).waitFor();
    const crates = body.locator("article.kcard").filter({ has: page.getByRole("link", { name: "Crate", exact: true }) });
    await crates.getByRole("link", { name: /seikika-api$/ }).waitFor();
    await crates.getByRole("link", { name: /^\d+ more →$/ }).waitFor();
    await body.getByRole("searchbox", { name: "Search kinds or entities" }).fill("seikika-cli");
    await crates.locator(".kcard-n").getByText(/^1 of \d+$/).waitFor();
    assert.equal(await crates.locator(".kcard-m li").count(), 1);
    if (page.viewportSize().width < 1100) {
      const rail = page.getByRole("navigation", { name: "Report sections" });
      await showSections(page);
      const meta = rail.getByRole("button", { name: "Meta-standards", exact: true });
      const views = rail.getByRole("tab", { name: /^Meta-standard Scorecards/ });
      if (await meta.getAttribute("aria-expanded") === "true") await meta.press("Enter");
      await views.waitFor({ state: "hidden" });
      await rail.getByRole("tab", { name: /^Scorecards/ }).waitFor();
      await meta.press("Enter");
      await views.waitFor();
      await meta.press("Enter");
      await views.waitFor({ state: "hidden" });
    }
    await body.getByRole("link", { name: "Browse inventory", exact: true }).click();
    await body.getByRole("heading", { name: "Catalog", exact: true }).waitFor();
    await body.getByRole("searchbox", { name: "Search kinds or entities" }).fill("seikika-cli");
    await crates.getByRole("link", { name: /seikika-cli$/ }).waitFor();
    await crates.locator(".kcard-n").getByText(/^1 of [0-9]+$/).waitFor();
    await page.evaluate(() => { location.hash = "campaigns"; });
    const search = body.getByRole("searchbox", { name: "Search campaigns" });
    await search.fill("coverage");
    await body.getByLabel("Standing", { exact: true }).selectOption("off");
    await page.waitForURL(url => url.hash.includes("q=coverage") && url.hash.includes("filter=off"));
    const share = page.getByRole("button", {name:"Share", exact:true});
    await share.click();
    const dialog = page.getByRole("dialog", {name:"Share this view"});
    const name = "Coverage " + page.viewportSize().width;
    await dialog.getByLabel("View name", { exact: true }).fill(name);
    await dialog.getByRole("button", { name: "Save view", exact: true }).click();
    const saved = dialog.locator(".saved a").filter({ hasText: name }).first();
    const href = await saved.getAttribute("href");
    assert.match(href, /q=coverage/);
    assert.match(await dialog.getByLabel("View link").inputValue(), /q=coverage/);
    await page.keyboard.press("Escape");
    await dialog.waitFor({state:"hidden"});
    await search.fill("");
    await page.waitForURL(url => !url.hash.includes("q=coverage"));
    await share.click();
    await saved.click();
    // The same card is visible before hashchange restores the saved filters.
    await page.waitForFunction(input => input.value === "coverage", await search.elementHandle());
    await body.locator(".campaign-cards a").filter({ hasText: "Raise line coverage" }).first().waitFor();
    assert.equal(await search.inputValue(), "coverage");
    await body.locator(".campaign-cards a").filter({ hasText: "Raise line coverage" }).first().click();
    await body.locator(".campaign-progress").getByText(/meet the goal/).waitFor();
    assert.equal(await body.locator(".entity-shell.has-roster").count(), 0);
  },
  "pages-seikika-for-seikika--languages": async (page) => {
    // The work's list: the language profile's own meta-standard rates Rust too, but sets no level here.
    const body = page.locator("#report-body");
    const rust = body.locator(".kind-card").filter({ has: page.getByRole("link", { name: "Rust", exact: true }) }).first();
    await rust.getByText("Languages under AI review", { exact: false }).first().waitFor();
    assert.equal(await rust.getByText("Programming language standards").count(), 0);
    // It says so, under the bar, rather than leaving the reader to wonder where it went.
    await body.locator(".set-aside").getByText(/meta-standards' side: Programming language standards/).waitFor();
    // A kind with levels never also says nothing rates it.
    assert.equal(await body.getByText("No scorecard rates this kind.").count(), 0);
  },
  "pages-seikika-for-seikika--language-rust": async (page) => {
    const body = page.locator("#report-body");
    // The meta-standard that rates Rust is marked as one and comes after the standards.
    const chips = await body.locator(".lvchip-card").allInnerTexts();
    const meta = chips.findIndex(c => c.startsWith("Meta-standard · "));
    assert.ok(meta >= 0 && chips.slice(meta).every(c => c.startsWith("Meta-standard · ")), JSON.stringify(chips));
    // Its level keeps the meta-standard's own word, not the standard's.
    assert.match(await body.locator(".lvchip").filter({ hasText: "Meta-standard · " }).first().locator(".lvchip-level").innerText(), /^Bronze/i);
    // A short ladder can end at bronze. Show its ceiling and proof without a trip past relationships.
    assert.deepEqual(chips, ["Languages under AI review", "Meta-standard · Programming language standards"]);
    assert.ok(await body.locator(".lvchip-card").evaluateAll(links => links.every(link =>
      link.scrollWidth <= link.clientWidth + 1 && link.scrollHeight <= link.clientHeight + 1 &&
      getComputedStyle(link).textOverflow !== "ellipsis")), "Show complete scorecard names");
    assert.match(await body.locator(".lvchips-total").first().innerText(), /Not in scope · Maintained language checks/);
    for (const [i, passed] of [6, 1].entries()) {
      const chip = body.locator(".lvchip").nth(i);
      assert.equal(await chip.locator(".lvchip-top").innerText(), "Top level");
      const proof = chip.locator(".lvchip-count");
      assert.ok((await proof.innerText()).startsWith(`${passed} of ${passed} passed`));
      await proof.press("Enter");
      await body.locator(".rc-row[open] summary:focus .rc-name b").waitFor();
      assert.deepEqual(await body.locator(".rc-row[open] summary:focus .rc-name b").allInnerTexts(),
        [chips[i].replace(/^Meta-standard · /, "")]);
    }
    // Each extension's facts read in its owner's words, never as a machine name.
    await body.getByText("Reviewed by Open Code Review: Reviewed files").first().waitFor();
    await body.getByText("Lines, counted by tokei: Code lines").first().waitFor();
    assert.equal(await body.locator("dt").filter({ hasText: /^(Ocr|Tokei) / }).count(), 0);
    // The relation the page names comes before a package's hundreds of reviewed files.
    const headings = await body.locator(".related-compact dt, .related-collection h6").allInnerTexts();
    const units = headings.findIndex(h => h.startsWith("Mostly written in it"));
    const files = headings.findIndex(h => h.startsWith("Language · Reviewed file"));
    assert.ok(units >= 0 && files > units, JSON.stringify(headings));
  },
  "pages-seikika-for-seikika--catalog-kind": async (page) => {
    // Cards lead with the facts the kind's display features, under each crate's levels.
    const card = page.locator(".kind-card").filter({ hasText: "seikika-cli" }).first();
    await card.getByText("Code", { exact: true }).waitFor();
    await card.getByText("Line coverage", { exact: true }).waitFor();
    assert.match(await card.getByRole("link", { name: "seikika-cli", exact: true }).getAttribute("href"), /^#entity\/crate%3Aseikika-cli/);
    assert.equal(await page.locator("#report-body").getByText("No scorecard rates this kind.").count(), 0);
    if (page.viewportSize().width <= 600) {
      await page.getByText("About this kind and its levels", { exact: true }).press("Enter");
    }
    const cohort = page.getByRole("link", { name: "19 bronze not assessed" });
    await cohort.press("Enter");
    await page.getByText("19 of 40 crates", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Grid", exact: true }).click();
    await page.locator(".grid-count").filter({ hasText: "19 of 40 rows" }).waitFor();
    await page.getByRole("button", { name: "Stop filtering to lowest level bronze · Not assessed" }).click();
    await page.locator(".grid-count").filter({ hasText: "40 of 40 rows" }).waitFor();
    const row = page.locator("tr").filter({ hasText: "seikika-derive" }).first();
    assert.match(await row.innerText(), /Provisional · 2 missing check results/);
  },
  "pages-seikika-for-seikika--catalog-kind-grid": async (page) => {
    const grid = page.locator("#report-body");
    await grid.getByRole("columnheader", { name: /Code/ }).first().waitFor();
    // Each column has the common data-grid menu: sort, filter, group, move, pin, hide.
    await grid.getByRole("button", { name: "Column options for Code" }).click();
    for (const item of ["Sort ascending", "Sort descending", "Filter…", "Group by Code", "Move left", "Move right", "Pin to start", "Hide column"]) {
      await page.getByRole("menuitem", { name: item }).waitFor();
    }
    await page.getByRole("menuitem", { name: "Filter…" }).click();
    const op = grid.locator(".sk-filter select[data-op]").first();
    await op.selectOption("gt");
    await grid.locator(".sk-filter [data-value]").first().fill("5000");
    const status = await grid.locator(".grid-count").innerText();
    assert.match(status, /match(?:es)? the filter/, status);
    const [shown, total] = status.match(/([\d,]+) of ([\d,]+) rows/).slice(1).map(n => Number(n.replaceAll(",", "")));
    assert.ok(shown > 0 && shown < total, status);
  },
  "pages-seikika-for-seikika--meta-health": async page => {
    const missing = page.locator('.meta-health .scope-summary a[data-bucket="vacuous"]');
    await missing.click();
    await page.getByRole("heading",{name:"Meta-standard check map"}).waitFor();
    await page.locator('.outcomes td[data-bucket="vacuous"] a').first().click();
    await page.locator('.branch[data-bucket="vacuous"]').waitFor();
    assert.match(page.url(),/role=meta/);
  },
  "pages-seikika-for-seikika--meta-catalog": async (page) => {
    const body = page.locator("#report-body");
    const navigate = path => page.evaluate(path => { location.hash = path; }, path);
    const enc = encodeURIComponent;
    const hash = () => new URL(page.url()).hash;
    // The page's text once it stops changing, so a late render isn't compared half drawn.
    const settled = async () => {
      let text = await body.innerText();
      for (let i = 0; i < 20; i++) {
        await page.waitForTimeout(150);
        const next = await body.innerText();
        if (next === text) return text;
        text = next;
      }
      return text;
    };
    // Waits for the same text as `expected`; a mismatch names the first line that differs and the hash.
    const sameText = async (expected, label) => {
      let text = await settled();
      for (let i = 0; i < 20 && text !== expected; i++) {
        await page.waitForTimeout(250);
        text = await body.innerText();
      }
      if (text === expected) return;
      const want = expected.split("\n"), got = text.split("\n");
      const at = Array.from({ length: Math.max(want.length, got.length) }, (_, n) => n).find(n => want[n] !== got[n]);
      assert.fail(`${label}: line ${at + 1} reads ${JSON.stringify(got[at])}, not ${JSON.stringify(want[at])}, at ${hash()}`);
    };
    // Each detail page links back to its kind's list; the list's search finds it again, and an entity
    // link opens the same page. Kinds with an entity page link back from the breadcrumb.
    const cases = [
      ["scorecard:seikika/maintainer-skill", "maintainer-skill", "scorecard/maintainer-skill", "Agent skills", "scorecards"],
      ["rule:seikika/maintainer-skill/has-example", "has-example", "rule/maintainer-skill/has-example", "has-example", "catalog/Rule"],
      ["campaign:seikika/cli-skill-coverage", "cli skills", "campaign/cli-skill-coverage", "CLI skills present", "campaigns"],
      ["campaign:seikika/sharpen-rubrics", "rubric", "campaign/sharpen-rubrics", "Rubrics that let assessors agree", "campaigns?role=meta"],
      ["track:seikika/standards", "check themselves", "track/standards-that-check-themselves", "Standards that check themselves", "tracks?role=meta"],
      ["track:seikika/delivery", "supply chain", "track/ci-and-supply-chain", "CI and supply chain", "tracks"],
      ["scorecard:seikika/vs-backstage-capabilities", "scorecard:seikika/vs-backstage-capabilities", "compare/vs-backstage-capabilities", "Every factor", "catalog/Scorecard"],
      ["rubric:seikika/testing-contract-quality", "testing contract", "rubric/rubric%3Aseikika%2Ftesting-contract-quality", "Testing contract quality", "rubrics"],
      ["assessment:crate-design/crate:seikika-expr", "seikika-expr", "assessment/assessment%3Acrate-design%2Fcrate%3Aseikika-expr", "Verdict", "assessments"],
      ["action:seikika/Review skill", null, "action/action%3Aseikika%2FReview%20skill", "Review skill", null],
    ];
    for (const [id, search, path, heading, list] of cases) {
      if (!list) {
        await showSections(page);
        await page.getByRole("tab", { name: /^Actions/ }).click();
        await body.getByRole("combobox", { name: "Action" }).selectOption({ label: "Review skill" });
        assert.equal(new URL(page.url()).hash, "#" + path);
        await body.getByRole("heading", { name: heading, exact: true }).first().waitFor();
        continue;
      }
      await navigate(path);
      await body.getByRole("heading", { name: heading, exact: true }).first().waitFor();
      // The breadcrumb leads to the list that holds the entity, which its search then finds.
      const backToKind = body.locator(`:is(a.crumb, .crumb a, .report-catalog-details a)[href="#${list}"]:visible`).first();
      await backToKind.waitFor();
      // Neither the entity's page nor the menu points at the other side's list, which leaves it out.
      if (/^(track|campaign|rubric):/.test(id)) {
        const other = list.includes("?") ? list.split("?")[0] : list + "?role=meta";
        assert.equal(await body.locator(`.entity-shell a[href="#${other}"]`).count(), 0, `${id} links to #${other}, which leaves it out`);
        const tab = (list.includes("?") ? "meta-" : "") + list.split("?")[0];
        assert.equal(await page.locator('[role="tab"][aria-selected="true"]').first().getAttribute("id"), "tab-" + tab, `${id}: the menu item`);
      }
      const detail = await settled();
      await backToKind.click();
      await page.waitForURL(url => url.hash === "#" + list);
      // The hash changes before the view does, and an entity page's roster has a search box of its own
      // that links to the page itself: wait for the list to replace it.
      await body.locator(".entity-shell").first().waitFor({ state: "detached" });
      const searchbox = body.getByRole("searchbox").first();
      await searchbox.fill(search);
      const found = body.locator(`a[href="#${path}"], a[href="#entity/${enc(id)}"]`).first();
      await found.waitFor({ timeout: 10_000 }).catch(async () => {
        const value = await searchbox.inputValue().catch(() => "(no search box)");
        assert.fail(`${id}: no link after searching ${JSON.stringify(search)} at ${hash()}; the search box holds ${JSON.stringify(value)}`);
      });
      await found.click();
      await page.waitForURL(url => url.hash === "#" + path || url.hash === "#entity/" + enc(id));
      // A comparison's catalog and entity links open the scorecard it compares by.
      const compared = path.startsWith("compare/");
      if (compared) await body.getByRole("heading", { name: "Capabilities", exact: true }).first().waitFor();
      else {
        await body.getByRole("heading", { name: heading, exact: true }).first().waitFor();
        await sameText(detail, `${id} detail from its list`);
      }
      const query = id.startsWith("rubric:") ? "?q=testing%20contract" : "";
      // An entity link opens the same page, at its own address or at the entity's.
      const entity = "#entity/" + enc(id) + query;
      const before = new URL(page.url()).hash;
      await navigate(entity.slice(1));
      await page.waitForURL(url => url.hash === "#" + path + query || url.hash === entity);
      const landed = new URL(page.url()).hash;
      if (compared) await body.getByRole("heading", { name: "Capabilities", exact: true }).first().waitFor();
      else {
        await body.getByRole("heading", { name: heading, exact: true }).first().waitFor();
        await sameText(detail, `${id} detail from an entity link`);
      }
      if (query) {
        await page.goBack();
        await page.waitForURL(url => url.hash === before);
        await page.goForward();
        await page.waitForURL(url => url.hash === landed);
      }
    }
    await showSections(page);
    await page.getByRole("tab", { name: /^Campaigns/ }).click();
    await body.getByRole("heading", { name: "Campaigns", exact: true }).waitFor();
    // A comparison says how the scorecard it compares by is evaluated, and opens its rule results.
    await navigate("compare/vs-backstage-capabilities");
    await body.getByRole("heading", { name: "How this scorecard is evaluated", exact: true }).waitFor();
    await body.getByText("Show rule results", { exact: true }).click();
    await body.locator(".report-catalog-scores .sc-block").first().waitFor();
    // A scorecard's entity page shows its catalog fields and links to its rules.
    await navigate("scorecard/maintainer-skill");
    await body.getByText("Skill scorecard catalog field", { exact: true }).first().waitFor({ state: "attached" });
    const rule = "#entity/" + enc("rule:seikika/maintainer-skill/has-example");
    await body.locator(`a[href="${rule}"]:visible, a[href="#rule/maintainer-skill/has-example"]:visible`).first().click();
    await page.waitForURL(url => url.hash === "#rule/maintainer-skill/has-example" || url.hash === rule);
    await body.getByRole("heading", { name: "How it is decided" }).waitFor();
    await navigate("entity/" + enc("scorecard:example/maintainer-skill"));
    const fields = body.locator('details[data-section="fields"]:not([open]) > summary');
    if (await fields.isVisible()) await fields.click();
    await body.getByText("Example portal catalog field", { exact: true }).waitFor();
    assert.equal(await body.getByRole("heading", { name: "Catalog details" }).count(), 0);
  },
  "pages-assessments--rubric-detail": async (page) => {
    await page.waitForURL(url => url.hash === "#rubric/rubric%3Aseikika%2Ftesting-contract-quality");
    await page.getByRole("heading", { name: "Testing contract quality", exact: true }).waitFor();
    await page.getByRole("heading", { name: "Rubric criteria", exact: true }).waitFor();
  },
  "design-system-components-scores-and-progress--campaign-bars": async (page) => {
    const segments = await page.locator(".kpi-bar.short span.hollow").evaluateAll(
      (nodes) => nodes.map((node) => getComputedStyle(node).backgroundImage),
    );
    return segments.length === 1 && segments[0].includes("repeating-linear-gradient")
      ? [] : ["the unassessed part of a below-target campaign must render hatched"];
  },
  "states-comparison-not-measured-yet--tracks": async (page) => {
    const tracks = await page.locator(".track").filter({ hasText: "SpiceDB" }).allInnerTexts();
    return tracks.length === 1 && /not measured yet/i.test(tracks[0]) && !/never behind/i.test(tracks[0])
      ? [] : ["an unmeasured comparison track must report that it has no measurements"];
  },
  "pages-assessments--recent-runs": async (page) => {
    const status = await page.locator(".assessment-runs .grid-count").innerText();
    const total = Number(status.match(/of ([\d,]+) rows/)?.[1]?.replaceAll(",", ""));
    assert.ok(total > 12, status);
    await page.getByRole("searchbox", { name: "Search runs" }).fill("seikika-expr");
    await page.locator(".assessment-runs tr").filter({ hasText: "Historical review" }).getByText("Stale · same assessor").waitFor();
    const run = page.locator(".assessment-runs").getByRole("link", { name: "seikika-expr", exact: true });
    await run.click();
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
    await page.goBack();
    await page.getByRole("searchbox", { name: "Search runs" }).waitFor();
    assert.equal(await page.getByRole("searchbox", { name: "Search runs" }).inputValue(), "seikika-expr");
    await run.click();
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
    await page.getByRole("heading", { name: "Is this record well-formed?" }).waitFor();
    await page.getByText("4 of 4 criteria passed", { exact: true }).waitFor();
    await page.getByText("No current independent review", { exact: true }).waitFor();
    await page.getByText("Recorded verdict", { exact: false }).waitFor();
    await page.locator(".assessment-criteria summary").first().focus();
    await page.keyboard.press("Enter");
    assert.equal(await page.locator(".assessment-criteria details").first().getAttribute("open"), "");
    await page.getByRole("link", { name: "Assessments are well-formed" }).waitFor();
    await page.getByRole("link", { name: "Read the recorded review" }).click();
    await page.getByRole("heading", { name: /Historical review of .*seikika-expr/ }).waitFor();
    await page.getByText("Recorded review verdict", { exact: true }).waitFor();
    await page.getByText("Stale · same assessor", { exact: true }).waitFor();
    assert.equal(await page.locator(".assessment-verdict-line .assessment-verdict").getAttribute("data-verdict"), "recorded");
    await page.getByRole("link", { name: "Assessment quality rubric", exact: true }).click();
    await page.getByRole("heading", { name: "Rubric criteria" }).waitFor();
    assert.match(await page.getByRole("link", { name: "How assessments are reviewed" }).getAttribute("href"), /^https:/);
    await page.getByRole("link", { name: /^View \d+ run/ }).click();
    await page.getByRole("region", { name: "Recent runs" }).waitFor();
    assert.equal(await page.getByRole("combobox", { name: "Rubric" }).inputValue(), "rubric:seikika/assessment-quality");
    await page.getByRole("searchbox", { name: "Search runs" }).fill("this-does-not-match");
    await page.getByRole("button", { name: "Clear filters" }).click();
    assert.equal(await page.getByRole("combobox", { name: "Rubric" }).inputValue(), "");
  },
  "pages-assessments--failed-review": async (page) => {
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
    const failed = page.locator(".assessment-criteria details").filter({ has: page.locator('[data-verdict="fail"]') }).first();
    assert.equal(await failed.getAttribute("open"), "");
    await failed.getByText("Suggested change").waitFor();
    await page.getByRole("heading", { name: "Evidence", exact: true }).waitFor();
    assert.equal(await page.locator(".assessment-summary").getAttribute("open"), "");
    await page.getByText("The record and the files it cites, as of the recorded snapshot; links come from criterion explanations.").waitFor();
    await page.getByRole("link", { name: "Open the reviewed assessment →" }).click();
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
  },
  "pages-assessments--no-evidence-references": async (page) => {
    await page.getByText("No record path, citations, or links were published for this assessment.").waitFor();
    await page.getByRole("list", { name: "Rubric guidance" }).waitFor();
  },
  "pages-assessments--missing-run": async (page) => {
    await page.getByRole("heading", { name: "Assessment page not found" }).waitFor();
    await page.getByRole("link", { name: "Browse assessment runs" }).click();
    await page.getByRole("region", { name: "Recent runs" }).waitFor();
  },
  "pages-assessments--timed-run": async (page) => {
    const first = page.locator(".assessment-runs tbody tr").filter({ has: page.getByRole("link") }).first();
    assert.match(await first.innerText(), /seikika-expr/i);
    assert.equal(await first.locator("time").innerText(), "Nov 27, 2026, 20:42 UTC");
    assert.equal(await first.locator("time").getAttribute("datetime"), "2026-11-27T21:42:00+01:00");
    const dateOnly = page.locator('.assessment-runs time[datetime="2026-11-27"]').first();
    assert.equal(await dateOnly.innerText(), "Nov 27, 2026");
    await first.getByRole("link").click();
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
    assert.equal(await page.locator('.assessment-meta time[datetime="2026-11-27T21:42:00+01:00"]').innerText(), "Nov 27, 2026, 20:42 UTC");
  },
  "pages-assessments--no-assessments": async (page) => {
    await page.getByRole("heading", { name: "No assessment runs yet" }).waitFor();
    await page.getByRole("link", { name: "Rubrics 0" }).click();
    await page.getByText("This snapshot has no rubric definitions.").waitFor();
  },
  "pages-assessments--federated-runs": async (page) => {
    await page.getByRole("searchbox", { name: "Search runs" }).fill("seikika-expr");
    const run = page.locator(".assessment-runs").getByRole("link", { name: "seikika-expr", exact: true });
    assert.match(await run.getAttribute("href"), /^#assessment\/%40seikika/);
    await run.click();
    await page.getByRole("link", { name: "Crate design rubric" }).click();
    await page.getByRole("link", { name: "Seikika workspace and crate boundaries" }).waitFor();
    await page.getByRole("heading", { name: "Rubric quality" }).waitFor();
    await page.getByRole("link", { name: "Assessments", exact: true }).click();
    await page.getByRole("searchbox", { name: "Search runs" }).fill("unrelated");
    await page.getByText("No runs match your filters.").waitFor();
  },
  "hosted-portal--public-catalog": async (page) => {
    assert.equal(await page.getByRole("tab").count(), 1);
    assert.equal(await page.getByRole("link", { name: "Public scorecards" }).count(), 0);
    assert.equal(await page.getByRole("link", { name: "Operations" }).getAttribute("href"), "/ops");
    await page.locator('#report-body a[href="#catalog/Repository"]').first().click();
    // Read the kind page, not the home it replaces, before checking that it offers no CEL filter.
    await page.locator("#kind-list").waitFor();
    assert.equal(await page.getByRole("textbox", { name: /CEL filter/ }).count(), 0);
    await page.locator('a[href="#entity/repository%3Aledger"]').first().click();
    await page.getByRole("heading", { name: "example/ledger", exact: true }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Source" }).getAttribute("href"), "https://github.com/example/ledger");
    assert.equal(await page.getByRole("button", { name: "Refresh" }).count(), 0);
  },
  "hosted-portal--guest-report-without-scorecards": async (page) => {
    await showSections(page);
    await page.getByRole("tab", { name: /Catalog/ }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Public scorecards" }).count(), 0);
  },
  "hosted-portal--guest-report-different-scorecard": async (page) => {
    await page.getByRole("link", { name: "Public scorecards" }).click();
    await page.waitForURL(url => url.hash === "#scorecards");
    // The home's inventory links the scorecard too, so wait until the scorecards page has replaced it.
    await page.waitForFunction(() => document.querySelectorAll('#report-body a[href="#scorecard/recovery"]').length === 1);
    const recovery = page.locator('#report-body a[href="#scorecard/recovery"]');
    await recovery.waitFor();
    assert.match(await recovery.innerText(), /Recovery readiness/);
    assert.equal(await page.locator('#report-body a[href="#scorecard/readiness"]').count(), 0);
  },
  "hosted-portal--guest-report": async (page) => {
    await showSections(page);
    await page.getByRole("tab", { name: /Catalog/ }).waitFor();
    await page.getByRole("link", { name: "Public scorecards" }).click();
    await page.waitForURL(url => url.hash === "#scorecards");
    // The home's inventory links this scorecard twice, so wait until the scorecards page has replaced it.
    await page.waitForFunction(() => document.querySelectorAll('#report-body a[href="#scorecard/readiness"]').length === 1);
    const readiness = page.locator('#report-body a[href="#scorecard/readiness"]');
    await readiness.waitFor();
    assert.match(await readiness.innerText(), /Production readiness/);
    assert.equal(await page.getByRole("link", { name: "Operations" }).getAttribute("href"), "/ops");
    const search = page.getByRole("combobox", { name: "Search", exact: true });
    await search.fill("checkout");
    await search.press("Enter");
    await page.getByRole("row").filter({ hasText: "Checkout" }).first().waitFor();
  },
  "hosted-portal--assessments": async (page) => {
    await showSections(page);
    await page.getByRole("tab", { name: /^Assessments/ }).waitFor();
    const run = page.locator(".assessment-runs tbody tr").filter({ has: page.getByRole("link") }).first().getByRole("link");
    assert.match(await run.getAttribute("href"), /^#assessment\//);
  },
  "hosted-portal--assessment-run": async (page) => {
    await page.getByRole("heading", { name: /^(Review )?[Vv]erdict$/ }).waitFor();
    assert.match(await page.getByRole("link", { name: "Crate design rubric" }).getAttribute("href"), /^#rubric\//);
    assert.equal(await page.getByRole("link", { name: "Assessments are well-formed" }).getAttribute("href"), "#scorecard/meta-assessment");
    // The subject leads the page and links to its catalog page, apart from the rubric and the record's meta-standards.
    const subject = page.locator(".assessment-subject");
    assert.match(await subject.locator(".assessment-subject-name a").getAttribute("href"), /^#entity\//);
    await subject.getByRole("link", { name: /in the catalog/ }).waitFor();
  },
};
const VIEWS = [
  { name: "desktop-light", viewport: { width: 1280, height: 800 }, colorScheme: "light" },
  { name: "desktop-dark", viewport: { width: 1280, height: 800 }, colorScheme: "dark" },
  { name: "mobile-light", viewport: { width: 390, height: 844 }, colorScheme: "light" },
  { name: "mobile-dark", viewport: { width: 390, height: 844 }, colorScheme: "dark" },
];
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };

const server = createServer((req, res) => {
  const pathname = new URL(req.url, "http://x").pathname;
  if (pathname === "/favicon.ico") {
    res.writeHead(204).end();
    return;
  }
  const path = join(dir, pathname === "/" ? "index.html" : decodeURIComponent(pathname));
  if (!path.startsWith(dir) || !existsSync(path) || statSync(path).isDirectory()) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": TYPES[extname(path)] || "application/octet-stream" }).end(readFileSync(path));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = "http://127.0.0.1:" + server.address().port;

const index = JSON.parse(readFileSync(join(dir, "index.json"), "utf8"));
const reviewMap = JSON.parse(readFileSync(new URL("../stories/review-map.json", import.meta.url), "utf8"));
const reviewProblems = reviewMapProblems(reviewMap, index);
if (reviewProblems.length) { server.close(); throw new Error(reviewProblems.join("\n")); }
const stories = Object.values(index.entries).filter((e) => e.type === "story"
  && (!filter || e.id.includes(filter)) && (!contractsOnly || Object.hasOwn(contracts, e.id)));
const missingContracts = Object.keys(contracts).filter(id => (!filter || id.includes(filter))
  && !stories.some(story => story.id === id));
if (!stories.length || missingContracts.length) {
  server.close();
  throw new Error("No matching stories or missing reader-task stories: " + missingContracts.join(", "));
}

const shotName = (story, view) => join(failuresDir, `${story.id}--${view.name}.png`);
async function screenshot(page, story, view) {
  if (!failuresDir) return undefined;
  const path = shotName(story, view);
  try {
    await page.screenshot({ path, fullPage: true, timeout: 10_000 });
    return path;
  } catch {
    return undefined;
  }
}

async function probe(context, story, view, last) {
  const page = await context.newPage();
  try {
    const result = await check(page, story, view);
    if (result.failures.length) result.screenshot = await screenshot(page, story, view);
    return result;
  } catch (error) {
    if (last) error.screenshot = await screenshot(page, story, view);
    throw error;
  } finally {
    await page.close();
  }
}

async function check(page, story, view) {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text() + " (" + message.location().url + ")");
  });
  await page.goto(base + "/iframe.html?viewMode=story&id=" + story.id);
  await page.waitForFunction(() => {
    const root = document.querySelector("#storybook-root");
    if (!root || !root.firstElementChild) return false;
    const report = root.querySelector("#report-body");
    return !report || !!report.querySelector(".view, .report-actions, .portal-decisions, .fd")?.firstElementChild;
  }, null, { timeout: 15000 });
  // Storybook shows a story whose own interaction (`play`) failed, so ask it how the story ended.
  await page.waitForFunction(() => window.__STORYBOOK_ADDONS_CHANNEL__?.last("storyFinished"), null, { timeout: 15000 });
  const interaction = await page.evaluate(() => {
    const thrown = window.__STORYBOOK_ADDONS_CHANNEL__.last("playFunctionThrewException")?.[0];
    return thrown && (thrown.message ?? String(thrown)).split("\n")[0];
  });
  await page.waitForTimeout(100);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  // Text squeezed into a column a few letters wide ("r u n" in a flex callout) overflows nothing,
  // so look for runs of text far taller than they are wide.
  const stacked = await page.evaluate(() => {
    const out = [];
    const walk = document.createTreeWalker(document, NodeFilter.SHOW_TEXT);
    for (let t = walk.nextNode(); t; t = walk.nextNode()) {
      const s = t.textContent.trim();
      const p = t.parentElement;
      if (s.length < 3 || !p || p.closest("svg,style,script,select,option")) continue;
      const r = document.createRange();
      r.selectNodeContents(t);
      const b = r.getBoundingClientRect();
      const fs = parseFloat(getComputedStyle(p).fontSize) || 14;
      if (b.width > 0 && b.width < fs * 2.5 && b.height > fs * 4) out.push(s.slice(0, 30));
    }
    return out;
  });
  // A page that fits a phone can still hide columns inside a box that scrolls sideways. Pages people
  // write and the grid, which has its own controls, may scroll. A list that the portal lays out may not.
  const cut = view.viewport.width >= 600 || !story.id.startsWith("hosted-portal--") ? [] : await page.evaluate(() =>
    [...document.querySelectorAll("main table")].filter(table => !table.closest(".doc-page, .grid-scroll"))
      .filter(table => [table, table.parentElement].some(box => box.scrollWidth > box.clientWidth + 1 && getComputedStyle(box).overflowX !== "visible"))
      .map(table => table.getAttribute("aria-label") ?? table.caption?.textContent ?? table.className));
  await page.addScriptTag({ content: axeSource });
  const axe = await page.evaluate(async (tags) => {
    const r = await window.axe.run(document, { resultTypes: ["violations"], runOnly: { type: "tag", values: tags } });
    return r.violations
      .filter((v) => v.impact === "serious" || v.impact === "critical")
      .map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length, first: v.nodes[0] && v.nodes[0].target.join(" > ") }));
  }, TAGS);
  const failures = [
    // Storybook also logs a failed interaction, followed by the whole page.
    ...errors.filter((e) => !interaction || !e.includes(interaction)).map((e) => "script error: " + e),
    ...(interaction ? ["the story's play function failed: " + interaction] : []),
    ...axe.map((v) => `axe ${v.id} (${v.impact}) on ${v.nodes} node(s), first ${v.first}`),
    ...(view.viewport.width < 600 && overflow > 0 ? ["scrolls sideways by " + overflow + " px"] : []),
    ...cut.map(name => "a table is cut off on a phone: " + name),
    ...(stacked.length ? ["text squeezed into a narrow column: " + stacked.slice(0, 3).map((s) => JSON.stringify(s)).join(", ")] : []),
    ...(await contracts[story.id]?.(page) ?? []),
  ];
  return { story: story.id, view: view.name, overflow, axe, errors, failures };
}

const browser = await launchChromium();
// Keep browser caches for the shared Storybook assets. Each case uses a fresh page.
const contexts = await Promise.all(VIEWS.map(view =>
  browser.newContext({ viewport: view.viewport, colorScheme: view.colorScheme, reducedMotion: "reduce" }),
));
const jobs = stories.flatMap(story => VIEWS.map((view, index) => [story, view, contexts[index]]));
const results = [];
let next = 0;
await Promise.all(
  Array.from({ length: 4 }, async () => {
    while (next < jobs.length) {
      const [s, v, context] = jobs[next++];
      // A probe that throws (a render timeout on a busy machine, a race in a reader task) is retried
      // once. Both attempts are reported when they fail differently.
      let first;
      for (let attempt = 1; ; attempt++) {
        try {
          results.push({ ...(await probe(context, s, v, attempt === 2)), attempts: attempt });
          if (attempt > 1) console.log(`RETRY ${s.id} [${v.name}] rendered on attempt ${attempt}; the first attempt: ${first.message}`);
          break;
        } catch (e) {
          const failure = failureDetail(e, "probe.mjs");
          if (attempt < 2) { first = failure; continue; }
          results.push({
            story: s.id, view: v.name, attempts: attempt, screenshot: e.screenshot,
            failures: ["did not render: " + failure.message],
            detail: [...failure.detail, ...(first.message !== failure.message ? ["first attempt: " + first.message] : [])],
          });
          break;
        }
      }
      if (results.length % 40 === 0) console.log(`Probed ${results.length}/${jobs.length} story views`);
    }
  }),
);
await browser.close();
server.close();

results.sort((a, b) => a.story.localeCompare(b.story) || a.view.localeCompare(b.view));
const failed = results.filter((r) => r.failures.length);
for (const r of failed) {
  for (const f of r.failures) console.log(`FAIL ${r.story} [${r.view}] ${f}`);
  for (const line of r.detail ?? []) console.log("    " + line);
  if (r.screenshot) console.log("    screenshot: " + r.screenshot);
}
if (opt("out")) writeFileSync(opt("out"), JSON.stringify(results, null, 2) + "\n");
console.log(`${stories.length} stories × ${VIEWS.length} views: ${results.length - failed.length} passed, ${failed.length} failed`);
process.exit(failed.length ? 1 : 0);
