// Exercise the same embedded assets that ship in seikika serve and seikika report.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { Script } from "node:vm";
import { setTimeout as delay } from "node:timers/promises";
import axe from "axe-core";
import { chromium, firefox, webkit } from "playwright";
import { createFixture } from "../../../examples/catalog-ui-extensions/fixture.mjs";

const engine = new Map([["chromium", chromium], ["firefox", firefox], ["webkit", webkit]])
  .get(process.env.SEIKIKA_TEST_BROWSER ?? "chromium");
if (!engine) throw new Error("SEIKIKA_TEST_BROWSER must be chromium, firefox or webkit");

const root = fileURLToPath(new URL("../../../", import.meta.url));
const example = join(root, "examples/catalog-ui-extensions/dist/catalog.js");
const binary = process.env.SEIKIKA_BIN ?? join(root, "target/debug/seikika");
const temp = await mkdtemp(join(tmpdir(), "seikika-extension-check-"));
// The rollback rehearsal supplies a preserved extension build to compare with the rebuilt stock CLI.
const { values } = parseArgs({ options: { "previous-report": { type: "string" } } });
const previousReport = values["previous-report"];
const snapshotDir = join(temp, "report");
const staticDir = join(temp, "site");
const route = "#entity/repository%3Apayments-api";
const errors = [];
const listen = server => new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
const origin = server => "http://127.0.0.1:" + server.address().port;
let browser, portal;
const site = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  try {
    // Serve only known generated routes and flat hashed assets.
    const file = /^\/_astro\/[\w.-]+$/.test(path) ? join(staticDir, path) :
      path === "/offline" ? join(temp, "offline.html") :
      path === "/previous" ? previousReport :
      path === "/catalog-demo/" ? join(staticDir, "catalog-demo/index.html") : undefined;
    if (!file) return res.writeHead(404).end();
    const type = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript" }[extname(file)];
    const content = await readFile(file);
    res.writeHead(200, { "Content-Type": type, "Cache-Control": "no-store" }).end(content);
  } catch (error) { console.error(error.message); res.writeHead(404).end(); }
});

function staticBuild(extensions, data = join(snapshotDir, "report.json")) {
  execFileSync("pnpm", ["exec", "astro", "build", "--config", "scripts/fixtures/catalog-site.config.mjs"], {
    cwd: join(root, "npm/report-ui"),
    env: { ...process.env, CATALOG_TEST_SITE: staticDir, CATALOG_TEST_SNAPSHOT: data, CATALOG_TEST_EXTENSIONS: extensions ?? "" },
  });
}

// Hold the actual optional asset while the operator navigates with the default catalog.
async function checkSlowBundle(browser, url, search = false) {
  const page = await browser.newPage({ serviceWorkers: "block" });
  const release = Promise.withResolvers();
  let requested = 0;
  try {
    await page.route(/\/catalog\.[^/]+\.js$/, async route => {
      requested++;
      await release.promise;
      await route.continue();
    });
    const listReads = [];
    page.on("request", request => {
      const address = new URL(request.url());
      if (address.pathname === "/v1/entities") listReads.push("REST");
      if (address.pathname === "/v1/graphql" && request.postDataJSON().operationName === "Search") listReads.push("Search");
    });
    await page.goto(url, { waitUntil: "commit" });
    if (search) {
      const result = page.getByRole("link", { name: "Payments API", exact: true });
      await result.waitFor();
      assert.deepEqual(listReads, ["Search"]);
      assert.equal(requested, 0, "search does not load catalog components");
      await result.click();
    } else {
      await page.locator("#tab-catalog").waitFor();
      assert.equal(requested, 0, "catalog listing does not load detail components");
      await page.evaluate(() => { location.hash = "entity/repository%3Apayments-api"; });
    }
    await valueOf(page, "releasedAt").getByText("2024-03-10T07:00:00Z", { exact: true }).waitFor({ timeout: 10000 });
    await page.evaluate(() => { location.hash = "entity/group%3Apayments"; });
    await page.getByRole("heading", { name: "Fields", exact: true }).waitFor();
    release.resolve();
    await page.locator('[data-catalog-extension="example/group-grid"]').waitFor();
    assert.equal(requested, 1, "concurrent fields and layouts share one optional chunk");
    assert.equal(await page.getByRole("button", { name: "Show UTC" }).count(), 0);
  } finally {
    release.resolve();
    await page.close();
  }
}

// Exercise guest negotiation and ordinary errors through the production search UI.
async function checkSearchAudience(browser, live, guest) {
  const page = await browser.newPage();
  try {
    const reads = [];
    await page.route("**/v1/graphql", route => {
      if (route.request().postDataJSON().operationName !== "Search") return route.continue();
      reads.push("Search");
      return route.fulfill({ status: guest ? 401 : 403, json: { title: "Forbidden" } });
    });
    await page.route("**/v1/entities?**", async route => {
      reads.push(new URL(route.request().url()).searchParams.get("fields"));
      return route.fulfill({ json: { items: [{ id: "repository:public", fields: { title: "Public" } }],
        viewer: { method: "guest" } } });
    });
    await page.goto(live + "/report#search?q=public");
    if (guest) {
      await page.getByRole("link", { name: "Public", exact: true }).waitFor();
      assert.deepEqual(reads, ["Search", null]);
      assert.equal(await page.getByRole("columnheader", { name: "Owner" }).count(), 0);
    } else {
      await page.getByRole("alert").getByText("Forbidden", { exact: true }).waitFor();
      assert.deepEqual(reads, ["Search"]);
    }
  } finally { await page.close(); }
}

// Rows are labelled in words ("Released at"); `data-field` keeps the field's own name.
const valueOf = (page, name) => page.locator(`dt[data-field="${name}"]`).locator("+ dd");

async function checkExample(page, url, live = false) {
  const eager = [];
  const track = request => {
    const { pathname } = new URL(request.url());
    if (pathname === "/v1/rebellion" || pathname.startsWith("/v1/views/entity/")) eager.push(pathname);
    if (pathname === "/v1/graphql") {
      const ops = [request.postDataJSON()].flat().map(op => op.operationName);
      if (ops.includes("EntityTools")) eager.push(ops);
    }
  };
  if (live) page.on("request", track);
  await page.goto(url);
  const toggle = page.getByRole("button", { name: "Show UTC" });
  await toggle.waitFor();
  const layout = page.locator('[data-catalog-extension="example/catalog-grid"]');
  const slots = await layout.evaluate(el => [...el.shadowRoot.querySelectorAll("slot")].map(slot =>
    [slot.parentElement.className, slot.name, slot.assignedElements().map(node => node.slot)]));
  assert.deepEqual(slots, [["summary-grid", "context", ["context"]], ["summary-grid", "actions", ["actions"]],
    ["detail-grid", "facts", ["facts"]], ["detail-grid", "scores", ["scores"]]]);
  await layout.locator('[slot="facts"]').getByRole("heading", { name: "Fields", exact: true }).waitFor();
  await layout.locator('[slot="actions"]').getByRole("link", { name: "Preview actions for Payments API" }).waitFor();
  assert.match(await layout.locator('[slot="scores"]').innerText(), /scorecard|level|bronze/i);
  if (live) {
    await layout.locator('[slot="context"]').getByRole("button", { name: "Refresh" }).waitFor();
    page.off("request", track);
    assert.equal(eager.length, 1);
    assert(eager[0].includes("EntityTools") && eager[0].includes("EntityHistory"));
  }
  for (const [name, iso, text] of [
    ["releasedAt", "2024-03-10T07:00:00.000Z", /10 mars 2024.*8:00:00/],
    ["nextReviewAt", "2024-11-03T06:30:00.000Z", /3 nov\. 2024.*7:30:00/],
    ["observedAt", "2024-02-29T23:30:00.000Z", /1 mars 2024.*0:30:00/],
  ]) {
    const dd = valueOf(page, name);
    assert.equal(await dd.locator("time").getAttribute("datetime"), iso);
    assert.equal(await dd.locator("time").getAttribute("lang"), "fr-FR");
    assert.match(await dd.locator("time").innerText(), text);
    // The source is said once when most fields share it, so read it from the row's data.
    assert.match(await dd.getAttribute("data-source"), /native/);
  }
  await toggle.focus();
  await toggle.press("Space");
  assert.equal(await toggle.getAttribute("aria-pressed"), "true");
  assert.equal(await valueOf(page, "releasedAt").locator("time").innerText(), "2024-03-10T07:00:00.000Z");
  assert.equal(await layout.locator(".detail-grid").evaluate(el => getComputedStyle(el).gridTemplateColumns.split(" ").length), 2);
  await page.setViewportSize({ width: 390, height: 844 });
  assert.equal(await layout.locator(".detail-grid").evaluate(el => getComputedStyle(el).gridTemplateColumns.split(" ").length), 1);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "phone layout fits viewport");
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.evaluate(() => { location.hash = "entity/repository%3Acheckout-web"; });
  await valueOf(page, "releasedAt").getByText("pending", { exact: true }).waitFor();
  assert.equal(await toggle.count(), 0);
  for (const [id, extension] of [["group:payments", "group-grid"], ["user:alice", "user-grid"]]) {
    await page.evaluate(id => { location.hash = "entity/" + encodeURIComponent(id); }, id);
    const other = page.locator('[data-catalog-extension="example/' + extension + '"]');
    await other.locator('[slot="facts"]').getByRole("heading", { name: "Fields", exact: true }).waitFor();
    assert.deepEqual(await other.evaluate(el => [...el.shadowRoot.querySelectorAll("slot")].map(slot =>
      [slot.name, slot.assignedElements().length])), [["context", 1], ["actions", 1], ["facts", 1], ["scores", 1]]);
  }
  await checkVersion2(page);
  await page.evaluate(() => { location.hash = "entity/repository%3Apayments-api"; });
  await toggle.waitFor();
  assert.equal(await toggle.getAttribute("aria-pressed"), "false", "new entity gets fresh component state");
}

// Version 2: the Vue page arranges the GitHubApp sections the host draws, and one of them holds
// the React block the page spec places, with the text the core evaluated.
async function checkVersion2(page) {
  await page.evaluate(() => { location.hash = "entity/githubapp%3Arenovate"; });
  const host = page.locator('[data-catalog-extension="example/app-page"]');
  await host.waitFor();
  const block = host.locator('[data-catalog-extension="example/permission-list"]');
  await block.getByText("renovate asks for these permissions.", { exact: true }).waitFor();
  assert.deepEqual(await block.locator("li code").allInnerTexts(), ["checks", "contents", "issues", "metadata", "pull_requests"]);
  const slots = await host.evaluate(el => Object.fromEntries([...el.shadowRoot.querySelectorAll("slot")]
    .map(slot => [slot.name, slot.assignedElements().map(node => node.dataset.section)])));
  assert.deepEqual(slots.permissions, ["permissions"], "the block's section fills its slot");
  for (const [name, assigned] of Object.entries(slots)) {
    assert(assigned.every(section => section === name), `slot ${name} holds only its own section`);
  }
  assert.equal(await host.locator(":scope > [data-section]").evaluateAll(nodes => nodes.filter(n => !n.assignedSlot).length), 0,
    "every drawn section is placed by the page");
}

// A block asks the portal as the reader, and takes its section with it when it has nothing to say.
async function checkReaderBlock(page, live) {
  const section = page.locator('[data-section="for-you"]');
  await page.goto(live + "/?as=alice#entity/githubapp%3Arenovate");
  await section.getByText("Alice looks after this app.").waitFor();
  await page.goto(live + "/?as=dave#entity/githubapp%3Arenovate");
  await page.getByText("renovate asks for these permissions.", { exact: true }).waitFor();
  await section.waitFor({ state: "detached" });
}

async function checkCatalog() {
  const fixture = await createFixture(temp);
  const env = { ...process.env, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_STATE_DIR: join(temp, "state") };
  execFileSync(binary, ["validate", fixture], { stdio: "inherit", env });
  execFileSync(binary, ["report", fixture, "--fixtures", "-o", "web", "--out", snapshotDir], { env });
  // The sibling JS file from -o web remains consumable as a classic script.
  new Script(await readFile(join(snapshotDir, "seikika-report.js"), "utf8"));
  execFileSync(binary, ["report", fixture, "--fixtures", "-o", "html", "--out", join(temp, "offline.html")], { env });
  const keeper = createServer();
  await listen(keeper);
  const live = origin(keeper);
  await new Promise(resolve => keeper.close(resolve));
  portal = spawn(binary, ["serve", fixture, "--fixtures", "--listen", new URL(live).host], { env, stdio: "ignore" });
  let ready = false;
  for (let i = 0; i < 100 && portal.exitCode === null; i++) {
    if (await fetch(live + "/readyz").then(r => r.ok).catch(() => false)) { ready = true; break; }
    await delay(100);
  }
  assert(ready, "fixture portal ready");
  await listen(site);
  browser = await engine.launch(engine === chromium ? { executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE } : {});
  console.log("Testing catalog extensions with", engine.name(), browser.version());
  const context = await browser.newContext({ locale: "fr-FR", timezoneId: "Europe/Paris", viewport: { width: 1280, height: 900 } });
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  page.on("pageerror", error => { errors.push(error.message); console.error(error.message); });
  page.on("requestfailed", req => console.warn("Failed request", req.url(), req.failure()?.errorText));
  const entityUrl = live + "/e/repository%3Apayments-api?as=alice";
  if (previousReport) {
    for (const url of [entityUrl, origin(site) + "/offline" + route]) {
      await page.goto(url);
      await valueOf(page, "releasedAt").getByText("2024-03-10T07:00:00Z", { exact: true }).waitFor();
      assert.equal(await page.locator("[data-catalog-extension]").count(), 0);
    }
    await checkExample(page, origin(site) + "/previous" + route);
    assert.deepEqual(errors, []);
    console.log("PASS rollback: stock live and exported catalog, and previously exported interactive report");
    return;
  }
  const noJs = await browser.newPage({ javaScriptEnabled: false });
  await noJs.goto(entityUrl);
  await noJs.getByRole("heading", { name: "Payments API" }).waitFor();
  const ssr = await fetch(entityUrl);
  assert.equal(ssr.headers.get("cache-control"), "private, no-store");
  const document = await ssr.text();
  assert.match(document, /<h1>Payments API<\/h1>.*Owner: group:payments/s);
  const assets = [...document.matchAll(/(?:src|href)="(\/assets\/[^"]+)"/g)].map(match => match[1]);
  assert(assets.some(path => path.endsWith(".js")) && assets.some(path => path.endsWith(".css")));
  for (const path of new Set(assets)) {
    const request = encoding => fetch(live + path, { headers: { "accept-encoding": encoding } });
    const plain = await request("identity");
    const compressed = await request("gzip");
    assert.equal(plain.headers.get("content-encoding"), null);
    assert.equal(compressed.headers.get("content-encoding"), "gzip");
    assert.equal(compressed.headers.get("vary"), "Accept-Encoding");
    assert.match(compressed.headers.get("cache-control"), /immutable/);
    assert.deepEqual(await compressed.text(), await plain.text());
    assert.equal((await request("identity;q=0, gzip;q=0")).status, 406);
  }
  // The fixture includes both declared inverse relations and source-stored field/owner edges.
  for (const [target, expected] of [
    ["repository:payments-api", [["installedOn", "installation:4412"]]],
    ["group:payments", [["parent", "group:checkout"], ["ownerClaim", "repository:ledger"],
      ["ownedBy", "repository:payments-api"], ["ownerClaim", "repository:payments-api"]]],
  ]) {
    const response = await fetch(live + "/v1/entities/" + encodeURIComponent(target) + "/graph?direction=in", {
      headers: { "x-seikika-user": "dave" },
    });
    assert.equal(response.status, 200);
    const { edges } = await response.json();
    assert.deepEqual(edges.map(({ relation, from, to }) => [relation, from, to]),
      expected.map(([relation, from]) => [relation, from, target]));
  }
  await checkSlowBundle(browser, live + "/report?as=alice#search?q=payments-api", true);
  await checkSearchAudience(browser, live, true);
  await checkSearchAudience(browser, live, false);
  // Nothing is assigned to anybody yet, so the menu does not lead to an empty page.
  assert.equal(await page.getByRole("tab", { name: "Standard decisions", exact: true }).count(), 0);
  await writeFile(join(fixture, "rebellion-policy.json"), JSON.stringify({
    adopter: "acme",
    assignments: [{ id: "ownership", issuer: "org", standard: "release", revision: "r1",
      scope: "repository:payments-api", scorecard: "ownership", rule: "has-owner", delegates: ["alice"] }],
  }));
  await checkExample(page, entityUrl, true);
  await page.getByRole("link", { name: "Review assigned standards" }).waitFor();
  const assignments = page.waitForResponse(r => new URL(r.url()).pathname === "/v1/rebellion");
  await page.getByRole("tab", { name: "Standard decisions", exact: true }).click();
  assert.equal((await assignments).status(), 200);
  await page.getByRole("heading", { name: "Standard decisions", exact: true }).waitFor();
  await page.evaluate(() => { location.hash = "standard-decisions?entity=repository%3Aabsent-fixture"; });
  await page.getByText(/No visible standard assignments match this scope/).waitFor();
  console.log("PASS live entity SSR, localized fields, controls, projection, keyboard, responsive grids and remount");
  await checkReaderBlock(page, live);
  console.log("PASS a block that asks the portal as the reader, and leaves the page");
  if (process.env.SEIKIKA_OPENFGA_BIN) {
    await page.goto(live + "/?as=erin#entity/user%3Aalice");
    await valueOf(page, "email").locator(".redacted").waitFor();
    assert.equal(await page.getByText("alice@acme.example", { exact: true }).count(), 0);
    await page.goto(live + "/report/?as=dave#entity/user%3Aalice");
    await valueOf(page, "email").getByText("alice@acme.example", { exact: true }).waitFor();
    console.log("PASS local OpenFGA viewer-specific field redaction inside the Vue layout");
  } else console.log("SKIP live viewer comparison (set SEIKIKA_OPENFGA_BIN to enable)");

  staticBuild(example);
  const hosted = origin(site) + "/catalog-demo/";
  await noJs.goto(hosted);
  const published = JSON.parse(await readFile(join(snapshotDir, "report.json"), "utf8"));
  await noJs.getByRole("heading", { name: published.portal, exact: true }).waitFor();
  assert.match(await noJs.locator("body").innerText(), /Enable JavaScript to browse the report/);
  await noJs.close();
  const shell = await fetch(hosted).then(r => r.text());
  assert.match(shell, /Enable JavaScript to browse the report/);
  assert.match(shell, /id="seikika-report-data"/);
  await checkSlowBundle(browser, hosted + "#catalog");
  await checkExample(page, hosted + route);
  // Inspect rendered output and its composed accessibility tree, including shadow roots.
  await page.evaluate(axe.source);
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    const violations = await page.evaluate(async () => (await window.axe.run('[data-catalog-extension]', {
      runOnly: ["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"],
    })).violations.filter(v => ["critical", "serious"].includes(v.impact))
      .map(({ id, nodes }) => ({ id, nodes: nodes.map(({ target, failureSummary }) => ({ target, failureSummary })) })));
    assert.deepEqual(violations, [], colorScheme + " theme: " + JSON.stringify(violations));
  }
  console.log("PASS Astro host integration, static shell, interactions and light/dark scoped axe checks");

  const offline = origin(site) + "/offline";
  const offlineContext = await browser.newContext({
    locale: "fr-FR", timezoneId: "Europe/Paris", serviceWorkers: "block",
    viewport: { width: 1280, height: 900 },
  });
  const requests = [];
  await offlineContext.route("**/*", async route => {
    const request = route.request();
    requests.push(request.url());
    if (requests.length === 1 && request.isNavigationRequest() && request.url() === offline) return route.continue();
    return route.abort();
  });
  const offlinePage = await offlineContext.newPage();
  offlinePage.on("pageerror", error => errors.push(error.message));
  await checkExample(offlinePage, offline + route);
  assert.deepEqual(requests, [offline], "a fresh offline report requests only its initial document");
  await offlineContext.close();
  console.log("PASS CLI single-file report with subrequests blocked");

  staticBuild(undefined);
  await page.goto("about:blank");
  await page.goto(hosted + route);
  await valueOf(page, "releasedAt").waitFor();
  assert.match(await valueOf(page, "releasedAt").innerText(), /2024-03-10T07:00:00Z/);
  assert.equal(await page.locator("[data-catalog-extension]").count(), 0);
  console.log("PASS default rendering without a registry");

  const altered = JSON.parse(await readFile(join(snapshotDir, "report.json"), "utf8"));
  Object.assign(altered.entities["repository:payments-api"].fields, {
    secret: { redacted: true, reason: "Permission required" }, nullable: null, list: ["a", "b"],
  });
  const appPage = altered.kinds?.GitHubApp?.page;
  assert.ok(appPage, "the report carries the GitHubApp page spec");
  appPage.sections.find(section => section.id === "what").blocks.push({ "test/throwing-block": {} }, { "test/needs-missing": {} });
  const negative = join(temp, "invalid.json");
  await writeFile(negative, JSON.stringify(altered));
  const invalid = fileURLToPath(new URL("./fixtures/catalog-invalid.mjs", import.meta.url));
  staticBuild(invalid, negative);
  await page.goto("about:blank");
  await page.goto(hosted + route);
  await valueOf(page, "releasedAt").waitFor();
  assert.match(await valueOf(page, "releasedAt").innerText(), /2024-03-10T07:00:00Z/);
  for (const name of ["releasedAt", "nextReviewAt", "observedAt", "secret", "nullable", "list"]) {
    assert.equal(await valueOf(page, name).locator("[data-catalog-extension]").count(), 0, name);
  }
  assert.match(await valueOf(page, "secret").innerText(), /Permission required/);
  assert.match(await valueOf(page, "nullable").innerText(), /—/);
  assert.match(await valueOf(page, "list").innerText(), /^a\s+b$/);
  assert.match(await valueOf(page, "tier").innerText(), /1/);
  assert.equal(await valueOf(page, "ownerClaim").getByRole("link").getAttribute("href"), "#entity/group%3Apayments");
  const failed = page.locator('[data-catalog-extension="test/bad-layout"]');
  assert.deepEqual(await failed.evaluate(el => [...el.shadowRoot.children].map(node => node.name)), ["context", "scores", "facts", "actions"]);
  await failed.getByRole("heading", { name: "Fields", exact: true }).waitFor();
  await valueOf(page, "title").getByText("Payments API", { exact: true }).waitFor();
  assert.deepEqual(await page.evaluate(() => window.extensionAborts.sort()), ["field", "layout"]);
  // A page with a missing slot falls back to one slot per section, each holding its own section.
  await page.evaluate(() => { location.hash = "entity/githubapp%3Arenovate"; });
  const shortPage = page.locator('[data-catalog-extension="test/short-page"]');
  await shortPage.waitFor();
  await page.waitForFunction(() => document.querySelector('[data-catalog-extension="test/short-page"]')?.shadowRoot?.children.length > 1);
  const restored = await shortPage.evaluate(el => [...el.shadowRoot.children].map(slot => [slot.name, slot.assignedElements().map(n => n.dataset.section)]));
  assert.deepEqual(restored.map(([name]) => name), appPage.sections.map(section => section.id), "one slot per section after the fallback");
  for (const [name, assigned] of restored) assert(assigned.every(section => section === name), `slot ${name} holds its own section`);
  const thrown = page.locator('[data-catalog-extension="test/throwing-block"]');
  assert.deepEqual(await thrown.evaluate(el => [...el.shadowRoot.children].map(n => n.tagName)), ["SLOT"], "a throwing block leaves an empty slot");
  assert.equal(await page.getByText("partial block").count(), 0);
  assert.equal(await page.locator('[data-catalog-extension="test/needs-missing"]').count(), 0, "a block without its required field is left out");
  await page.evaluate(() => { location.hash = "entity/group%3Apayments"; });
  const changing = page.locator('[data-catalog-extension="test/changing-layout"]');
  await changing.getByRole("button", { name: "Remove facts region" }).click();
  await changing.getByRole("heading", { name: "Fields", exact: true }).waitFor();
  assert.deepEqual(await changing.evaluate(el => [...el.shadowRoot.children].map(node => node.name)), ["context", "scores", "facts", "actions"]);
  const broken = join(temp, "broken.mjs");
  await writeFile(broken, 'throw new Error("Module initialization failed"); export default [];');
  staticBuild(broken);
  await page.goto("about:blank");
  await page.goto(hosted + route);
  await valueOf(page, "releasedAt").getByText("2024-03-10T07:00:00Z", { exact: true }).waitFor();
  assert.equal(await page.locator("[data-catalog-extension]").count(), 0);
  assert.deepEqual(errors, []);
  console.log("PASS module-load, async/throwing mount, registration and updated-slot fallbacks, v2 page and block fallbacks, cleanup and protected values");
}

try {
  await checkCatalog();
} finally {
  await browser?.close();
  if (portal && portal.exitCode === null && portal.signalCode === null) {
    const closed = once(portal, "close");
    portal.kill();
    await closed;
  }
  if (site.listening) await new Promise(resolve => site.close(resolve));
  await rm(temp, { recursive: true, force: true });
}
