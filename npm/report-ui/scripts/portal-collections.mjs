import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { waitForCount } from "./browser-wait.mjs";

const require = createRequire(import.meta.url);
const id = { service: "service:payments-api", library: "library:payments-client", workflow: "workflow:release" };
const imported = ["component:worker", "component:cli"];
const asset = (type, fact) => ({ fields: { owner: { type: "string" }, [fact]: { type } }, display: { facts: ["owner", fact] } });
const software = {
  name: "software", title: "Software inventory", kinds: ["Service", "Library", "Workflow"],
  columns: ["owner"], members: Object.values(id),
};
const report = {
  portal: "Mixed asset fixture", snapshot: 19, viewerMethod: "guest", scorecards: {}, scores: {},
  catalog: { Service: [id.service], Library: [id.library], Workflow: [id.workflow], Component: imported },
  kinds: {
    Service: asset("integer", "replicas"), Library: asset("string", "registry"), Workflow: asset("string", "trigger"),
    Component: { fields: { lifecycle: { type: "string" }, replicas: { type: "integer" } }, display: { facts: ["lifecycle"] } },
  },
  entities: {
    [id.service]: { fields: { title: "Payments API", owner: "Payments", replicas: 0 } },
    [id.library]: { fields: { title: "Payments client", owner: "Platform", registry: "npm" } },
    [id.workflow]: { fields: { title: "Release workflow", owner: { redacted: true }, trigger: "Tag" } },
    [imported[0]]: { fields: { title: "Event worker", lifecycle: "production", replicas: 2 } },
    [imported[1]]: { fields: { title: "Invoice CLI", lifecycle: "experimental" } },
  },
  collections: [
    software,
    { name: "published", title: "Published packages", kinds: ["Library"], columns: ["owner"], members: [id.library] },
    { name: "imports", title: "Imported software", kinds: ["Component"], columns: ["lifecycle"],
      members: imported, cardFacts: { [imported[0]]: ["replicas"] } },
  ],
};

const layoutControls = "#catalog-collection .sk-view-switch";

async function accessible(page, state, contrastTarget) {
  const violations = await page.evaluate(async contrastTarget => {
    const runOnly = contrastTarget
      ? { type: "rule", values: ["color-contrast"] }
      : { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] };
    const results = await window.axe.run(document.querySelector(contrastTarget ?? "#catalog-collection"), { runOnly });
    return results.violations.filter(v => ["serious", "critical"].includes(v.impact))
      .map(v => ({ id: v.id, nodes: v.nodes.map(node => ({ target: node.target, summary: node.failureSummary })) }));
  }, contrastTarget);
  assert.deepEqual(violations, [], state + " meets the automated accessibility checks");
}

async function checkEntranceContrast(page, selector, state, target = selector) {
  const entrance = await page.locator(selector).evaluateHandle(async element => {
    const [animation] = element.getAnimations();
    animation.pause();
    await animation.ready;
    animation.currentTime = 60;
    return animation;
  });
  try {
    await accessible(page, state, target);
  } finally {
    await entrance.evaluate(animation => animation.finish());
    await entrance.dispose();
  }
}

async function checkLayoutContrast(page, collection, layout, touch) {
  const cards = collection.getByRole("button", { name: "Cards", exact: true });
  const grid = collection.getByRole("button", { name: "Grid", exact: true });
  await page.mouse.move(0, 0);
  await accessible(page, layout + " view");
  if (!touch) {
    await cards.hover();
    await accessible(page, layout + " view with Cards hovered", layoutControls);
    await grid.hover();
    await accessible(page, layout + " view with Grid hovered", layoutControls);
  }
  await page.mouse.move(0, 0);
  await cards.press("Tab");
  assert.ok(await grid.evaluate(button => button.matches(":focus-visible")));
  await accessible(page, layout + " view with Grid focused", layoutControls);
  await grid.press("Shift+Tab");
  assert.ok(await cards.evaluate(button => button.matches(":focus-visible")));
  await accessible(page, layout + " view with Cards focused", layoutControls);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1),
    "horizontal scrolling is confined to the grid");
}

async function collectionJourney(page, origin, touch) {
  await page.goto(new URL("#catalog", origin).href);
  await page.addScriptTag({ path: require.resolve("axe-core/axe.min.js") });
  const collections = page.getByRole("navigation", { name: "Collections" });
  const inventory = collections.getByRole("link", { name: "Software inventory" });
  await inventory.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Software inventory" }).waitFor();
  await checkEntranceContrast(page, "#catalog-collection", "Cards view during entrance", layoutControls);
  const collection = page.locator(".sk-collection");
  const cards = collection.getByRole("article");
  await waitForCount(cards, 3);
  const service = cards.filter({ has: page.getByRole("link", { name: "Payments API", exact: true }) });
  const library = cards.filter({ has: page.getByRole("link", { name: "Payments client", exact: true }) });
  const workflow = cards.filter({ has: page.getByRole("link", { name: "Release workflow", exact: true }) });
  await service.getByText("Replicas", { exact: true }).waitFor();
  await service.getByText("0", { exact: true }).waitFor();
  await library.getByText("Registry", { exact: true }).waitFor();
  await workflow.getByText("Trigger", { exact: true }).waitFor();
  assert.doesNotMatch(await service.innerText(), /Registry|Trigger/);
  assert.doesNotMatch(await library.innerText(), /Replicas|Trigger/);
  assert.match(await workflow.innerText(), /permission|restricted/i);
  await checkLayoutContrast(page, collection, "Cards", touch);

  const gridButton = collection.getByRole("button", { name: "Grid", exact: true });
  await gridButton.press("Enter");
  const table = collection.getByRole("table");
  await table.waitFor();
  assert.equal(await gridButton.getAttribute("aria-pressed"), "true");
  const headers = await table.getByRole("columnheader").allTextContents();
  assert.ok(headers.some(header => /Owner/.test(header)));
  assert.ok(headers.some(header => /Kind/.test(header)));
  assert.ok(headers.every(header => !/Replicas|Registry|Trigger/.test(header)));
  await checkLayoutContrast(page, collection, "Grid", touch);

  const search = collection.getByRole("searchbox", { name: "Search collection" });
  await search.fill("absent fixture");
  await waitForCount(collection.getByRole("link", { name: "Payments API" }), 0);
  assert.match(await collection.innerText(), /no .*match|no results|0 of 3/i);
  await search.fill("client");
  const detail = collection.getByRole("link", { name: "Payments client", exact: true });
  await detail.waitFor();
  await detail.press("Enter");
  await page.waitForURL(url => decodeURIComponent(url.hash).includes("entity/" + id.library));
  await page.getByRole("heading", { name: "Payments client", exact: true }).first().waitFor();
  const header = ".report-entity > .seikika-page-header";
  await checkEntranceContrast(page, header, "Entity heading during entrance");
  await page.goBack();
  await detail.waitFor();
  assert.equal(await search.inputValue(), "client", "back preserves the collection's search");
  assert.equal(await gridButton.getAttribute("aria-pressed"), "true", "back preserves the collection's layout");

  await page.goto(new URL("#catalog?collection=published", origin).href);
  await page.getByRole("heading", { name: "Published packages" }).waitFor();
  await collection.getByRole("link", { name: "Payments client", exact: true }).waitFor();
  assert.doesNotMatch(await collection.innerText(), /Release workflow|Payments API/);

  await page.goto(new URL("#catalog?collection=imports&view=cards", origin).href);
  const worker = cards.filter({ has: page.getByRole("link", { name: "Event worker" }) });
  const cli = cards.filter({ has: page.getByRole("link", { name: "Invoice CLI" }) });
  await worker.getByText("Replicas", { exact: true }).waitFor();
  await cli.getByText("Lifecycle", { exact: true }).waitFor();
  assert.doesNotMatch(await worker.innerText(), /Lifecycle/);
  assert.doesNotMatch(await cli.innerText(), /Replicas/);

  await page.goto(new URL("#catalog?collection=retired", origin).href);
  await page.getByRole("heading", { name: "Collection unavailable" }).waitFor();
  await page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("link", { name: "Catalog" }).press("Enter");
  await inventory.waitFor();
}

export async function checkMixedCollections(browser, origin) {
  for (const [width, colorScheme] of [[1280, "light"], [1280, "dark"], [390, "light"], [390, "dark"]]) {
    const touch = width === 390;
    const page = await browser.newPage({ viewport: { width, height: 844 }, hasTouch: touch, colorScheme });
    const errors = [];
    page.on("pageerror", e => errors.push(e.message));
    page.on("console", message => { if (message.type() === "error") errors.push(message.text()); });
    try {
      page.setDefaultTimeout(10_000);
      await page.route(url => url.pathname === "/v1/views/home", route => route.fulfill({ json: report }));
      await page.route(url => url.pathname === "/v1/graphql", route => {
        if (route.request().postDataJSON().operationName !== "PortalStatus") return route.continue();
        const portalStatus = { snapshot: report.snapshot, reading: 0, admin: false };
        return route.fulfill({
          headers: { "X-Seikika-Snapshot": String(report.snapshot) }, json: { data: { portalStatus } },
        });
      });
      await collectionJourney(page, origin, touch);
      assert.deepEqual(errors, [], "no uncaught errors during the mixed collection journey");
    } catch (error) {
      throw new Error("Browser " + width + " px " + colorScheme + ": " + page.url() + "\n" + errors.join("\n") + "\n" + (await page.locator("body").innerText()).slice(0, 1800), { cause: error });
    } finally {
      await page.close();
    }
  }
}

/** Follow the actual fixture's exported catalog, shared scorecard and typed backlinks without a server. */
export async function checkInventoryExport(browser, url) {
  const page = await browser.newPage();
  const network = [];
  const errors = [];
  try {
    page.setDefaultTimeout(10_000);
    page.on("pageerror", e => errors.push(e.message));
    const artifact = new URL(url);
    await page.route(/^https?:/, route => {
      const request = route.request();
      if (request.isNavigationRequest() && request.url() === artifact.href) return route.continue();
      network.push(request.url());
      return route.abort();
    });
    const open = route => page.goto(new URL("#" + route, url).href);
    await open("catalog?collection=software");
    const collection = page.locator(".sk-collection");
    await waitForCount(collection.getByRole("article"), 3);
    await collection.getByRole("link", { name: "Release workflow" }).waitFor();
    await collection.getByRole("link", { name: "Payments API" }).click();
    const relations = page.locator('[data-section="relate"]');
    const peer = entity => relations.locator('a[href="#entity/' + encodeURIComponent(entity) + '"]').first();
    await peer("datastore:ledger").waitFor();
    // Single-valued references appear with the detail fields, while lists appear under relations.
    await page.locator('main a[href="#entity/registration%3Aprod-17"]').first().waitFor();
    await peer(id.library).click();
    await peer(id.service).waitFor();
    await open("catalog?collection=source-declarations&view=grid");
    const table = collection.getByRole("table");
    await table.getByRole("row").filter({ hasText: "Payments API" }).getByText("services/payments").waitFor();
    await table.getByRole("row").filter({ hasText: "Payments client" }).getByText("—", { exact: true }).waitFor();
    assert.doesNotMatch(await table.innerText(), /Release workflow/);
    await open("scorecard/source-location");
    await page.getByText(/Rates entities implementing SourceLocated/).waitFor();
    await page.getByText("No failures observed. Some outcomes are unknown.").waitFor();
    const library = page.locator("details.ent").filter({ hasText: "library:payments-client" });
    const tally = library.locator("summary");
    assert.match(await tally.innerText(), /0 of 1 pass.*1 unknown/);
    assert.doesNotMatch(await tally.innerText(), /all pass|not run/);
    await tally.press("Enter");
    await library.getByText("Check the subject's collected evidence and the rule inputs,", { exact: false }).waitFor();
    assert.deepEqual(network, [], "the exported catalog supports every journey offline");
    assert.deepEqual(errors, [], "the generated report rendered its scorecard and both relationship directions");
  } finally {
    await page.close();
  }
}
