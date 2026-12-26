import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { checkInventoryExport } from "./portal-collections.mjs";
import { checkPublicGuides, checkReadingJourney } from "./public-guides.mjs";
import { checkPackageGuides } from "../../site/scripts/check-package-guides.mjs";
import { checkConnectorGuides } from "./connector-guides.mjs";
import { checkDocsChannels } from "./docs-channels.mjs";
import { launchChromium } from "./chromium.mjs";
import { waitForCount } from "./browser-wait.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const seikika = process.env.SEIKIKA_BIN ?? join(root, "target/debug/seikika");
const docs = resolve(root, "npm/site/dist");
const fixture = resolve(root, "examples/reference-portal");
const id = "repository:payments-api";
const temp = await mkdtemp(join(tmpdir(), "seikika-ui-smoke-"));
const exports = new Map([["/offline-artifact", "index.html"], ["/offline-inventory", "mixed-inventory.html"]]);
const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const site = createServer(async (request, response) => {
  const pathname = new URL(request.url, "http://localhost").pathname;
  if (pathname === "/favicon.ico") return response.writeHead(204).end();
  const offline = exports.get(pathname);
  const file = offline ? join(temp, offline) :
    resolve(docs, "." + decodeURIComponent(pathname), ...(pathname.endsWith("/") ? ["index.html"] : []));
  if (!offline && !file.startsWith(docs + sep)) return response.writeHead(404).end();
  try {
    const contents = await readFile(file);
    response.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream" }).end(contents);
  } catch {
    response.writeHead(404).end();
  }
});
const listen = server => new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));

async function checkReferenceGroups(page) {
  // A guide can have its own Reference section. Only the item's own summary names it.
  const groups = page.locator("#starlight__sidebar .top-level > li > details");
  const named = name => groups.filter({
    has: page.locator(":scope > summary > .group-label").getByText(name, { exact: true }),
  });
  const reference = named("Reference");
  assert.equal(await reference.count(), 1, "Reference is a top-level navigation group.");
  assert.equal(await named("Guides").count(), 1, "Guides is a sibling of Reference.");
  return reference;
}

// A snapshot published between loading the report and filtering it: the page says so, and
// updating applies the filter.
async function checkSnapshotAdvance(browser, portalOrigin, catalog) {
  const records = (await readFile(join(fixture, "fixtures/github.ndjson"), "utf8")).split("\n").filter(Boolean).map(JSON.parse);
  const record = records.find(({ kind, data }) => kind === "repository" && data.name === "checkout-web");
  record.data.default_branch_protected = !record.data.default_branch_protected;
  const page = await browser.newPage();
  page.setDefaultTimeout(15_000); // the page looks for a newer snapshot every 10 seconds
  page.on("response", recordSnapshots);
  // Hold the filter's request here, where a failed check ends the run through its cleanup.
  let held;
  const filtering = new Promise(resolve => { held = resolve; });
  await page.route("**/v1/entities?*", route => held(route), { times: 1 });
  // This wait ends at the page's time limit, so a page that never filters fails here.
  await Promise.all([page.waitForRequest("**/v1/entities?*"), page.goto(catalog)]);
  const request = await filtering;
  const pushed = await fetch(portalOrigin + "/v1/ingest", {
    method: "POST", headers: { "x-seikika-connector": "github" }, body: JSON.stringify(record),
  });
  assert(pushed.ok, `The fixture update was accepted: ${pushed.status}`);
  const { input_version: version } = await pushed.json();
  const published = await fetch(`${portalOrigin}/v1/entities/${encodeURIComponent(id)}?min_snapshot=${version}`, { headers: { "x-seikika-user": "alice" } });
  assert(published.ok, `The updated snapshot was published: ${published.status}`);
  await request.continue();
  await page.getByRole("alert").getByText("Update to the newer snapshot to apply this filter.").waitFor();
  await page.getByRole("button", { name: "Newer data — update" }).click();
  await page.getByText(/^1 repositor(y|ies)$/).waitFor(); // of five, so the filter applied
  await page.getByRole("link", { name: /Payments API|payments-api/ }).last().waitFor();
  assert.equal(await page.getByRole("alert").count(), 0);
  await page.close();
}

// When a check fails: what each open page shows, and the snapshot each portal read asked for and got.
const reads = [];
async function recordSnapshots(response) {
  const url = new URL(response.url());
  if (!url.pathname.startsWith("/v1/")) return;
  const read = { path: url.pathname, status: response.status(), expected: url.searchParams.get("min_snapshot") };
  reads.push(read);
  // The report carries its snapshot in the body, as npm/ui/src/api.ts reads it.
  read.returned = response.headers()["x-seikika-snapshot"] ??
    await response.json().then(body => body?.snapshot, () => undefined);
}
async function describePages(browser) {
  for (const page of browser?.contexts().flatMap(context => context.pages()) ?? []) {
    // A page that is stuck must not hold up the failure.
    const shown = await Promise.race([
      page.locator('[role="alert"], [role="status"], h1, h2').allTextContents().catch(() => []),
      new Promise(resolve => setTimeout(resolve, 2_000, ["no answer from the page"])),
    ]);
    console.error(`page ${page.url()}\n  shows: ${shown.map(text => text.trim()).filter(Boolean).slice(0, 12).join(" | ")}`);
  }
  console.error("last portal reads:");
  for (const { path, status, expected, returned } of reads.slice(-10)) {
    console.error(`  ${status} ${path} expected ${expected ?? "any"}, returned ${returned ?? "none"}`);
  }
}

let portal, browser;
try {
  await listen(site);
  const docsOrigin = "http://127.0.0.1:" + site.address().port + "/";
  const keeper = createServer();
  await listen(keeper);
  const port = keeper.address().port;
  await new Promise(resolve => keeper.close(resolve));
  const portalOrigin = "http://127.0.0.1:" + port;
  portal = spawn(seikika, ["serve", fixture, "--fixtures", "--listen", "127.0.0.1:" + port], {
    // The portal's connectors would publish newer snapshots for seconds after /readyz, while these
    // checks read (#660). Only checkSnapshotAdvance changes the data.
    env: { ...process.env, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_CONNECTORS: "off" },
    stdio: ["ignore", "ignore", "inherit"],
  });
  execFileSync(seikika, ["report", fixture, "--fixtures", "-o", "html", "--out", join(temp, "index.html")]);
  let ready = false;
  for (let check = 0; check < 60 && !ready; check++) {
    try { ready = (await fetch(portalOrigin + "/readyz")).ok; } catch {}
    if (!ready) await new Promise(resolve => setTimeout(resolve, 100));
  }
  assert(ready, "The fixture portal started");
  const portalHome = portalOrigin + "/?as=alice";
  const hostedShell = await fetch(portalHome).then(response => response.text());
  assert.equal(await fetch(portalOrigin + "/report/").then(response => response.text()), hostedShell);
  const entityUrl = portalOrigin + "/e/" + encodeURIComponent(id) + "?as=alice";
  const response = await fetch(entityUrl);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "private, no-store");
  assert.match(await response.text(), /Owner: group:payments/);

  browser = await launchChromium();
  const inventory = join(temp, exports.get("/offline-inventory"));
  execFileSync(seikika, ["report", join(root, "examples/mixed-software-inventory"), "--fixtures", "-o", "html", "--out", inventory]);
  await checkInventoryExport(browser, new URL("/offline-inventory", docsOrigin));
  const page = await browser.newPage();
  page.setDefaultTimeout(10_000);
  page.on("response", recordSnapshots);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(entityUrl);
  await page.locator("#root").getByRole("heading", { name: "Payments API" }).waitFor();
  await page.locator("#root .portal-entity-tools").waitFor();
  // The header names the owner by its title and keeps the id.
  await page.locator('#root a[title="group:payments"]', { hasText: /^Payments$/ }).first().waitFor();
  await page.getByRole("combobox", { name: "Search", exact: true }).fill("payments");
  await page.getByRole("combobox", { name: "Search", exact: true }).press("Enter");
  await page.getByRole("heading", { name: /Search.*payments/ }).waitFor();
  await page.getByRole("link", { name: "Payments API", exact: true }).waitFor();
  await page.getByRole("tab", { name: "Assessments", exact: true }).click();
  await page.getByRole("heading", { name: "No assessment runs yet" }).waitFor();
  await page.getByRole("link", { name: "Rubrics 0" }).click();
  await page.getByText("This snapshot has no rubric definitions.").waitFor();
  const filtered = portalOrigin + "/c/Repository?as=alice&filter=" + encodeURIComponent('entity.id == "' + id + '"');
  await page.goto(filtered);
  await page.getByRole("heading", { name: /Repositor/ }).last().waitFor();
  await page.getByRole("link", { name: /Payments API|payments-api/ }).last().waitFor();
  assert.match(new URL(page.url()).hash, /^#catalog\/Repository\?filter=/);
  // A catalog change between the report and the filter read reloads the report and applies the filter.
  const reportRead = url => url.pathname === "/v1/views/report";
  let reports = 0;
  await page.route(reportRead, async route => {
    if (reports++) return route.continue();
    const response = await route.fetch();
    const headers = { ...response.headers() };
    delete headers.etag;
    await route.fulfill({ response, headers, json: { ...await response.json(), snapshot: "0.earlier" } });
  });
  await page.reload();
  await page.getByRole("heading", { name: /Repositor/ }).last().waitFor();
  await page.getByRole("link", { name: /Payments API|payments-api/ }).last().waitFor();
  assert(reports > 1, "The report was read again");
  await page.unroute(reportRead);
  await page.getByRole("button", { name: "Clear CEL filter" }).click();
  await page.waitForURL(url => url.hash === "#catalog/Repository");
  await checkSnapshotAdvance(browser, portalOrigin, filtered);
  await page.getByRole("tab", { name: /^(Scorecards|Standards)\b/ }).click();
  await page.getByRole("heading", { name: "Scorecards", exact: true }).waitFor();
  await page.keyboard.press("Home");
  await page.waitForFunction(() => document.activeElement?.id === "tab-overview");
  await page.goto(portalOrigin + "/?as=erin#entity/user%3Aalice");
  await page.getByRole("heading", { name: "Alice Ng" }).waitFor();
  await page.locator(".redacted").filter({ hasText: "Visible to" }).first().waitFor();
  assert.equal(await page.getByText("alice@acme.example", { exact: true }).count(), 0);
  await page.goto(portalOrigin + "/report/?as=dave#entity/user%3Aalice");
  await page.getByText("alice@acme.example", { exact: true }).waitFor();
  await page.getByRole("tab", { name: "Operations" }).click();
  await page.getByRole("heading", { name: "Connectors", exact: true }).waitFor();
  const livePages = await browser.newPage();
  await livePages.goto(portalOrigin + "/?as=dave#scorecards");
  await livePages.getByRole("heading", { name: "Scorecards", exact: true }).waitFor();
  // The page says its name while it loads. The menu is whole once the data is there.
  await livePages.getByRole("tab", { name: /^(Scorecards|Standards)\b/ }).waitFor();
  const liveTabs = await livePages.getByRole("tab").evaluateAll(tabs => tabs.map(tab => tab.id));
  await livePages.close();

  const offlineUrl = new URL("/offline-artifact", docsOrigin).href;
  const offlineRequests = [];
  function recordRequest(request) {
    if (request.url() !== offlineUrl && new URL(request.url()).pathname !== "/favicon.ico") offlineRequests.push(request.url());
  }
  page.on("request", recordRequest);
  await page.goto(offlineUrl + "#entity/" + encodeURIComponent(id));
  await page.getByRole("heading", { name: "Payments API" }).waitFor();
  // The owner claim and the ownership record both link the group, by its name, with its id as the title.
  await page.locator('dl a[title="group:payments"]', { hasText: /^Payments$/ }).first().waitFor();
  // The portal adds its own sections. Every section of the report is in both.
  const offlineTabs = await page.getByRole("tab").evaluateAll(tabs => tabs.map(tab => tab.id));
  assert.deepEqual(offlineTabs.filter(tab => !liveTabs.includes(tab)), []);
  await page.getByRole("tab", { name: /^(Scorecards|Standards)\b/ }).click();
  await page.getByRole("heading", { name: "Scorecards", exact: true }).waitFor();
  await page.keyboard.press("Home");
  await page.waitForFunction(() =>
    document.activeElement?.id === "tab-overview" &&
    document.activeElement.getAttribute("aria-selected") === "true");
  await page.getByRole("tab", { name: "Assessments" }).click();
  await page.getByRole("heading", { name: "No assessment runs yet" }).waitFor();
  page.off("request", recordRequest);
  assert.deepEqual(offlineRequests, [], "The offline artifact must make no requests for code, styles, or data.");

  await page.goto(docsOrigin);
  assert.equal(await page.locator('link[rel="canonical"]').getAttribute("href"), "https://seikika.com/");
  assert.equal(await page.locator('link[rel="shortcut icon"]').getAttribute("href"), "/favicon.svg");
  for (const [chapter, lastStage] of [["standards-lifecycle", "Revise"], ["author-sdlc", "Production"]]) {
    const lifecycle = page.locator(`#${chapter} seikika-lifecycle[data-scroll]`);
    await lifecycle.locator(".lifecycle-stage").last().evaluate(stage => stage.scrollIntoView({ block: "start" }));
    await lifecycle.locator("[data-checkpoint][data-active]").getByText(lastStage, { exact: true }).waitFor();
  }
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.reload();
  assert.equal(await page.locator(".lifecycle-stage pre:visible").count(), 10);
  assert.equal(await page.locator(".visual-cursor:visible").count(), 0);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.getByRole("main").getByRole("link", { name: "Try the quickstart", exact: true }).click();
  await page.getByRole("heading", { name: "Quickstart", exact: true }).waitFor();

  async function openDocsFromHome() {
    await page.goto(docsOrigin);
    await page.getByRole("navigation", { name: "Main", exact: true })
      .getByRole("link", { name: "Docs", exact: true }).click();
    await page.getByRole("heading", { name: "Documentation", exact: true }).waitFor();
  }

  if (process.env.GITHUB_HEAD_REF === "changeset-release/version-packages") {
    const plan = JSON.parse(await readFile(join(root, ".changeset/release-plan.json"), "utf8"));
    if (plan.versions.seikika) {
      const preview = await browser.newPage({ javaScriptEnabled: false });
      await preview.route("**/*", route => route.abort());
      for (const route of ["reference", "packages"]) {
        const html = await readFile(join(root, "npm/site/.generated/candidate", route, "index.html"), "utf8");
        await preview.setContent(html);
        await checkReferenceGroups(preview);
      }
      await preview.close();
    }
  }
  await checkDocsChannels(page, docsOrigin);
  const nextOrigin = new URL('next/', docsOrigin).href;
  await checkConnectorGuides(page, nextOrigin, root);
  await page.goto(new URL('packages/', nextOrigin).href);
  await checkReferenceGroups(page);
  await checkPackageGuides(page, nextOrigin, root);
  await checkPublicGuides(page, docsOrigin, root);
  await checkReadingJourney(page, docsOrigin);

  await openDocsFromHome();
  await page.getByRole("main").getByRole("link", { name: "Browse Reference", exact: true }).click();
  await page.getByRole("heading", { name: "Reference", exact: true }).waitFor();
  const referenceGroup = await checkReferenceGroups(page);
  const lookups = await page.getByRole("main").locator(".sl-link-card a").evaluateAll(
    links => links.map(link => link.pathname));
  assert.deepEqual(lookups, [
    "/users/api/", "/reference/mcp/", "/start/cli/", "/reference/sdks/",
    "/operators/manifest/", "/reference/contracts/",
  ]);
  for (const path of lookups) {
    assert.equal(await referenceGroup.locator(`a[href="${path}"]`).count(), 1, path);
    assert.equal((await page.request.get(new URL(path, docsOrigin).href)).status(), 200, path);
  }
  await page.getByRole("main").getByRole("link", { name: "MCP tools", exact: true }).click();
  const toolIndex = page.getByRole("navigation", { name: "Built-in tools" });
  await toolIndex.waitFor();
  // Compare the workspace CLI against Next. Stable advertises the released CLI's tools.
  await page.goto(new URL("reference/mcp/", nextOrigin).href);
  await toolIndex.waitFor();
  const advertisedTools = execFileSync(seikika, ["describe"], { encoding: "utf8" }).trim().split("\n")
    .map(line => JSON.parse(line)).filter(record => record.kind === "mcp-tool").map(record => record.data.name).sort();
  assert.deepEqual((await toolIndex.getByRole("link").allTextContents()).sort(), advertisedTools);
  await toolIndex.getByRole("link", { name: "graph", exact: true }).click();
  const graph = page.getByRole("region", { name: "graph", exact: true });
  const direction = graph.getByRole("row").filter({ hasText: "direction" });
  await direction.waitFor();
  assert.deepEqual(await direction.getByRole("cell").allTextContents().then(cells => cells.slice(0, 2)), ["No", "in, out, both"]);
  await graph.getByRole("link", { name: "seikika graph", exact: true }).click();
  await page.locator("#graph").getByRole("heading", { name: "seikika graph" }).waitFor();
  assert.equal(new URL(page.url()).hash, "#graph");
  await page.goto(docsOrigin + "users/api/#action-runs");
  await page.locator("#action-runs").waitFor();

  // The published report has the same self-contained, hash-routed contract as the CLI export.
  await page.goto(docsOrigin + "report/");
  await page.locator("#report-body").waitFor();
  const reportEntity = await page.locator("#seikika-report-data").evaluate(node =>
    JSON.parse(node.textContent).catalog.Crate[0]);
  assert.equal((await page.request.get(docsOrigin + "report/data.json")).status(), 404);
  await page.getByRole("tab", { name: /Catalog/ }).first().click();
  await page.waitForURL(url => url.hash === "#catalog");
  await page.locator('#report-body a[href="#catalog/Crate"]').first().click();
  await page.waitForURL(url => url.hash === "#catalog/Crate");
  await page.goBack();
  await page.waitForURL(url => url.hash === "#catalog");
  await page.goto(docsOrigin + "report-hosted/#catalog/Crate");
  await page.waitForURL(url => url.pathname === "/report/" && url.hash === "#catalog/Crate");
  // GitHub Pages serves the custom 404 document at retired per-entity addresses.
  await page.route("**/report/entity/**", route => route.fulfill({
    status: 404, contentType: "text/html", path: join(docs, "404.html"),
  }), { times: 1 });
  await page.goto(docsOrigin + "report/entity/" + reportEntity + "/");
  await page.waitForURL(url => url.pathname === "/report/" && url.hash === "#entity/" + encodeURIComponent(reportEntity));
  await page.locator("#report-body h2:visible").first().waitFor();
  assert.equal(await page.getByText(/No entity has the id/).count(), 0);
  await page.goto(docsOrigin + "demo/organization/");
  await page.getByRole("heading", { name: "Seikika organization scorecards", exact: true }).waitFor();
  assert.equal(await page.locator("#organization-report-root, #organization-report-data, #report-body").count(), 0);
  if (process.env.SEIKIKA_REPORT_DATA || process.env.SEIKIKA_ORG_REPORT_DATA) {
    await page.getByRole("link", { name: "Benchmark authoring scorecard", exact: true }).click();
    await page.locator("#report-body").getByRole("heading", { name: /Benchmark authoring/ }).first().waitFor();
    await page.locator("#report-body").getByText("report-to-checkout", { exact: false }).first().waitFor();
    await page.goto(docsOrigin + "demo/organization/");
  }
  if (process.env.SEIKIKA_ORG_REPORT_DATA) {
    const snapshot = JSON.parse(await readFile(process.env.SEIKIKA_ORG_REPORT_DATA, "utf8"));
    await page.getByRole("link", { name: "Meta scoring scorecard", exact: true }).click();
    await page.locator("#report-body").getByRole("heading", { name: "Scorecards are well-formed", exact: true }).waitFor();
    assert.equal(new URL(page.url()).pathname, "/organization-report/");
    // A report whose reserved kinds use the model template opens the scorecard's entity page.
    assert.match(new URL(page.url()).hash, /^#(scorecard\/meta-scorecard|entity\/scorecard%3A[^%]+%2Fmeta-scorecard)$/);
    const names = snapshot.catalog.Repository.map(id => snapshot.entityOverview[id].name.toLowerCase());
    const workflows = snapshot.catalog.Workflow;
    assert(workflows.length > 0, "The organization workflow inventory is populated.");
    // The organization's workflows list like any kind: cards or the grid, grouped and picked by repository.
    await page.evaluate(() => location.hash = "catalog/Workflow?group=repository");
    const groups = page.locator("#kind-list .group-label > button");
    await groups.first().waitFor();
    assert(await groups.count() >= new Set(workflows.map(id => snapshot.entities[id].fields.repository)).size);
    const workflowSource = snapshot.entities[workflows[0]].fields.repository;
    await page.evaluate(() => location.hash = "catalog/Workflow?view=cards");
    const cards = page.locator("#kind-list .kind-card");
    const more = page.getByRole("button", { name: /^Show all/ });
    await cards.first().waitFor();
    if (await more.isVisible()) await more.click();
    await waitForCount(cards, count => count >= workflows.length);
    const fromSource = workflows.filter(id => snapshot.entities[id].fields.repository === workflowSource).length;
    await page.getByRole("combobox", { name: /^(Source repository|Catalog source)$/ }).selectOption({ label: "Source repository · " + workflowSource });
    // Wait for the filter before asking whether the shorter list still pages.
    await waitForCount(cards, count => count <= fromSource);
    if (await more.isVisible()) await more.click();
    await waitForCount(cards, fromSource);
    await cards.first().getByRole("link").first().click();
    await page.getByRole("link", { name: /Resolve zizmor findings · Federation standard/ }).waitFor();
    await page.locator('a[href^="#track/"]').filter({ hasText: /Workflow security · Federation standard/ }).waitFor();
    await page.goto(docsOrigin + "demo/organization/");
    const region = page.getByRole("region", { name: "Organization scores" });
    const repos = region.locator(".repo");
    await waitForCount(repos, names.length);
    assert.deepEqual((await repos.locator(":scope > summary > strong").allTextContents()).sort(), [...names].sort());
    assert.equal(await region.locator(".files [data-result]").count(), workflows.length);
    const records = await region.locator("a[download]").evaluateAll(links =>
      links.map(link => JSON.parse(decodeURIComponent(link.href.split(",")[1]))));
    assert.equal(records.length, names.length * 3 + workflows.length);
    assert.equal(new Set(records.map(r => r.anchor)).size, records.length);
    for (const { digest, collected, ...record } of records) {
      assert.equal(digest, createHash("sha256").update(JSON.stringify(record)).digest("hex"));
      assert.equal(record.revision, snapshot.entities["repository:" + record.repository].fields.commit ?? null);
      assert.equal(typeof collected === "string" || collected === null, true);
    }
    const byFile = new Map(records.filter(r => r.path).map(r => [r.repository + "/" + r.path, r]));
    for (const key of workflows) {
      const file = snapshot.entities[key].fields;
      const expected = file.audited !== true || !Array.isArray(file.findings) ? "unknown" : file.findings.length ? "fail" : "pass";
      assert.equal(byFile.get(file.repository.toLowerCase() + "/" + file.path)?.status, expected);
    }
    await page.locator("#role").selectOption({ index: 1 });
    await page.locator("#order").selectOption("name");
    const visible = region.locator(".repo:visible > summary > strong");
    await page.waitForFunction(() => {
      const rows = [...document.querySelectorAll("#projects .repo:not([hidden])")];
      const role = document.querySelector("#role").value;
      return rows.length > 0 && rows.every((row, i) => row.dataset.role === role &&
        (!i || rows[i - 1].dataset.name.localeCompare(row.dataset.name) <= 0));
    });
    const filtered = await visible.allTextContents();
    assert(filtered.length);
    await page.locator("#find-repo").fill("no matches here");
    await waitForCount(region.locator(".repo:visible"), 0);
    await page.locator("#clear-repos").press("Enter");
    await page.waitForFunction(() => document.activeElement?.id === "find-repo");
    await waitForCount(visible, filtered.length);
    assert.deepEqual(await visible.allTextContents(), filtered);
    assert.equal(await page.locator("#order").inputValue(), "name");
    await page.locator("#role").selectOption("");
    await waitForCount(region.locator(".repo:visible"), names.length);
    console.log(`The organization report renders ${names.length} public repositories.`);
    const example = region.locator("#repo-example-malicious-repo");
    const exampleScore = snapshot.scores["repo-hygiene"]["repository:seikika/example-malicious-repo"];
    const marker = exampleScore?.evidence?.["has-readme"]?.find(text => text.includes("<federation-marker>"));
    if (marker) {
      await example.locator(":scope > summary").click();
      await example.locator("#example-malicious-repo-readme > summary").click();
      await example.getByText(marker, { exact: true }).waitFor();
      assert.equal(await example.locator("federation-marker").count(), 0);
    }
    await page.goto(docsOrigin + "practices/readme/");
    await page.locator(".decisions details:has(a) > summary").first().click();
    await page.locator(".decisions a:visible").first().click();
    const linked = page.locator("details[data-result]:target");
    await linked.getByRole("link", { name: "Request correction" }).waitFor();
    assert.equal(await page.locator("#snapshot-notice").isVisible(), false);
    const stale = new URL(page.url());
    assert.match(stale.searchParams.get("proof"), /^[a-f0-9]{64}$/);
    stale.searchParams.set("proof", "changed");
    await page.goto(stale.href);
    await page.locator("#snapshot-notice").waitFor();
    if (snapshot.catalogAliases?.some(alias => alias.from === "repo:seikika/seikika")) {
      await page.goto(docsOrigin + "organization-report/#entity/" + encodeURIComponent("repository:seikika/seikika"));
      await page.getByRole("button", { name: "View source fields" }).press("Enter");
      await page.waitForFunction(() => document.activeElement?.textContent === "Inventory fields");
      await page.getByRole("tab", { name: /^Assessments/ }).first().click();
      // A nested publisher such as "Seikika for Seikika / Benchmark authoring" can sort
      // first. Only the direct publication owns the staged artifact's digest.
      const publisher = page.getByText("Seikika for Seikika", { exact: true });
      await page.locator(".assessment-runs tr").filter({ has: publisher }).getByRole("link").first().click();
      await page.getByRole("link", { name: "Publication details for Seikika for Seikika", exact: true }).press("Enter");
      const selected = page.locator('.report-sources [data-publication][aria-current="true"]:focus');
      await selected.waitFor();
      const children = [...(snapshot.children ?? []), ...(snapshot.sourceTree ?? []).filter(row => row.parent === 0)];
      const digest = children.find(child => child.key === "seikika/seikika")?.digest;
      assert.match(digest, /^[a-f0-9]{64}$/);
      assert.equal(await selected.locator("code").textContent(), "Artifact SHA-256 " + digest);
    }
  } else {
    await page.getByText("The public organization snapshot is temporarily unavailable.", { exact: false }).waitFor();
    assert.equal(await page.locator("#organization-report-data").count(), 0);
    assert.equal(await page.getByRole("link", { name: "Meta scoring scorecard", exact: true }).count(), 0);
    await page.getByRole("link", { name: "Seikika repositories on GitHub", exact: true }).waitFor();
  }
  await page.goto(docsOrigin + "demo/practices/");
  await waitForCount(page.locator(".shelf > a"), 4);
  await page.locator(".shelf > a").first().click();
  await page.getByRole("link", { name: "Download the practice kit" }).waitFor();
  await page.goto(docsOrigin + "storybook/?path=/story/hosted-portal--entity");
  await page.frameLocator("#storybook-preview-iframe").getByRole("heading", { name: "Checkout", exact: true }).waitFor();
  await page.goto(docsOrigin + "start/cli/");
  await page.getByRole("searchbox", { name: "Filter commands" }).fill("report");
  await page.getByText(/\d+ of \d+ commands/).waitFor();
  await page.goto(docsOrigin + "authors/npm/");
  await page.getByRole("link", { name: "@seikika/astro-report", exact: true }).waitFor();
  await page.getByRole("link", { name: "@seikika/ui", exact: true }).waitFor();

  for (const width of [320, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto(docsOrigin + "demo/organization/#catalog/Workflow?group=repository");
    if (process.env.SEIKIKA_ORG_REPORT_DATA) {
      await page.locator("#kind-list .group-label > button").first().waitFor();
      assert.equal(new URL(page.url()).pathname, "/organization-report/");
      assert.equal(await page.locator("header.header, [data-embedded]").count(), 0);
    }
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
      `The grouped organization report fits a ${width}px viewport.`);
  }
  await openDocsFromHome();
  await page.locator('button[popovertarget="starlight__sidebar"]').click();
  const mobileReference = page.locator("#starlight__sidebar").getByRole("link", { name: "Reference overview" });
  await mobileReference.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Reference", exact: true }).waitFor();
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
    "The Reference home fits the mobile viewport.");
  await page.getByRole("main").getByRole("link", { name: "MCP tools", exact: true }).click();
  await page.getByRole("table", { name: "Arguments for graph" }).waitFor();
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
    "The MCP argument tables fit the mobile viewport.");
  const story = id => docsOrigin + "storybook/iframe.html?viewMode=story&id=" + id;
  // The meta-standards track moved to the operators' own index (D01M8WNGJV4QYBRY621KEVSM8DA), so jump to a work track.
  await page.goto(story("pages-seikika-for-seikika--scorecards"));
  // The jump names whichever track has the most scorecards at none in the fixture, so read its name.
  const debtJump = page.locator(".sc-debt").getByRole("button");
  await debtJump.waitFor();
  const debtTrack = (await debtJump.textContent()).trim();
  await debtJump.click();
  await page.waitForFunction(name => document.activeElement?.textContent?.includes(name) &&
    document.activeElement.tagName === "H3", debtTrack);
  for (const width of [320, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto(story("pages-seikika-for-seikika--scorecard"));
    const filterJump = page.getByRole("button", { name: /Filter entities/ });
    await filterJump.waitFor();
    assert(await filterJump.evaluate(async button => {
      await document.fonts.ready;
      const { top, bottom } = button.getBoundingClientRect();
      return top >= 0 && bottom <= window.innerHeight;
    }), `The filters shortcut must be visible on entry at ${width}px.`);
    await filterJump.click();
    await page.waitForFunction(() => document.activeElement?.textContent === "Entities");
  }
  assert.deepEqual(errors, []);
  console.log("Hosted portal, offline report, Pages report, Storybook, reference navigation, CLI and MCP references, and npm, connector, and package directories passed.");
} catch (error) {
  await describePages(browser);
  throw error;
} finally {
  await browser?.close();
  portal?.kill();
  site.close();
  await rm(temp, { recursive: true, force: true });
}
