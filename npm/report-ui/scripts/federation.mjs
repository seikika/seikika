import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createServer } from "node:http";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { checkPortalActionRuns } from "./action-runs.mjs";
import { launchChromium } from "./chromium.mjs";
import { showSections, waitForCount } from "./browser-wait.mjs";

const binary = process.env.SEIKIKA_BIN;
assert(binary, "Set SEIKIKA_BIN to the built CLI");
const directory = await mkdtemp(join(tmpdir(), "seikika-federated-report-"));
const run = (cwd, cmd, ...args) => execFileSync(cmd, args, { cwd, encoding: "utf8" });
const git = (cwd, ...args) => run(cwd, "git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.test", ...args);
const listen = server => new Promise((resolve, reject) =>
  server.once("error", reject).listen(0, "127.0.0.1", resolve));
const pause = () => new Promise(resolve => setTimeout(resolve, 100));
const brands = { parent: "#635BFF", alpha: "#1ED760" };

function manifest(portal, scope = "") {
  const branding = brands[portal] ? `, branding: {color: "${brands[portal]}"}` : "";
  return `apiVersion: seikika.com/v1alpha1
portal: {name: ${portal}, title: "${portal} portal", owner: "group:maintainers", seikika: "0.2"${branding}}
connectors:
  - name: workspace
    package: builtin:runner
    runtime: in-image
    config:
      localOnly: true
      jobs:
        - name: workflow-facts
          command: [seikika-facts, data, --json]
          parse: ndjson
          kinds: [workflow-fact]
          jsonArg: {data: [{kind: workflow-fact, globs: [workflow.json]}]}
    records: [workflow-fact]
kinds:
  - name: Workflow
    title: GitHub Actions workflows
    identityFrom: [connector:workspace]
    fields:
      title: {type: string}
      findings: {type: integer}
      notes: {type: string}
    sources: {default: [connector:workspace]}
    map:
      - from: workspace/workflow-fact
        id: record.id
        set: record
tracks: [{name: workflow-security, title: Workflow security, owner: "group:maintainers"}]
campaigns:
  - name: zizmor
    title: Resolve zizmor findings
    owner: "group:maintainers"
    track: workflow-security
    status: active
    includes: [{scorecard: workflow-zizmor, atLeast: bronze}]
scorecards:
  - name: workflow-zizmor
    title: Workflow audit
    kind: Workflow
    owner: "group:maintainers"
    levels: [bronze]
    track: workflow-security
    facets: {summary: public, details: public}
    rules:
      - name: zizmor-clean
        level: bronze
        check: entity.findings == 0
        evidence: "['zizmor findings require review']"
        fix: Review the zizmor findings.
actions:
  - name: review-workflow
    kind: Workflow
    description: Review this workflow.
    permission: can_run_actions
    inputs:
      type: object
      required: [notes]
      properties:
        notes: {type: string, title: Reviewer notes}
        team: {type: string, title: Review team, enumFrom: "['release', 'security']"}
        notify: {type: boolean, title: Notify team}
    executor: {type: command, run: "printf 'Done'"}
    unverified: true
${scope}`;
}

async function configure(root, portal, findings, scope) {
  await mkdir(root, { recursive: true });
  await writeFile(join(root, "seikika.yaml"), manifest(portal, scope));
  await writeFile(join(root, "workflow.json"), JSON.stringify([{
    id: "workflow:ci", title: portal + " workflow", findings, notes: portal + " catalog data",
  }]));
}

const parent = join(directory, "parent");
const artifact = join(directory, "offline");
let server, browser, site;
try {
  for (const [key, findings] of [["alpha", 1], ["beta", 0]]) {
    const repo = join(directory, key);
    const child = join(repo, ".seikika");
    await configure(child, key, findings);
    await copyFile(join(child, "workflow.json"), join(repo, "workflow.json"));
    git(repo, "init", "-q", "-b", "main");
    run(repo, binary, "report", child, "-o", "web", "--out", join(directory, key + "-snapshot"));
    await copyFile(join(directory, key + "-snapshot", "report.json"), join(child, "report.json"));
    git(repo, "add", ".");
    git(repo, "commit", "-qm", "Publish child report");
  }
  const bad = join(directory, "invalid");
  await configure(join(bad, ".seikika"), "invalid", 0);
  await writeFile(join(bad, ".seikika", "report.json"), '{"catalog":{},"scorecards":[],"scores":{}}');
  git(bad, "init", "-q", "-b", "main");
  git(bad, "add", ".");
  git(bad, "commit", "-qm", "Publish an invalid report");
  await configure(parent, "parent", 0, `federation:
  children:
    - {git: "../alpha", key: alpha}
    - {git: "../beta", key: beta}
    - {git: "../invalid", key: invalid}
`);
  const env = { ...process.env, SEIKIKA_STATE_DIR: join(directory, "state") };
  delete env.DATABASE_URL;
  execFileSync(binary, ["report", parent, "-o", "web", "--out", artifact], { cwd: parent, env, stdio: "inherit" });
  const snapshot = JSON.parse(await readFile(join(artifact, "report.json"), "utf8"));
  assert.equal(snapshot.branding.color, brands.parent);
  assert.equal(snapshot.children[0].report.branding.color, brands.alpha);
  assert.deepEqual(snapshot.children.map(child => child.key), ["alpha", "beta", "invalid"]);
  assert(snapshot.children.slice(0, 2).every(child => child.report.catalog.Workflow.includes("workflow:ci")));
  assert.equal(snapshot.children[2].error, "The child snapshot could not be read.");

  site = createServer(async (_, response) =>
    response.writeHead(200, { "Content-Type": "text/html" }).end(await readFile(join(artifact, "index.html"))));
  await listen(site);
  const offline = "http://127.0.0.1:" + site.address().port;
  const socket = createServer();
  await listen(socket);
  const listenAddress = "127.0.0.1:" + socket.address().port;
  await new Promise(resolve => socket.close(resolve));
  const live = "http://" + listenAddress;
  server = spawn(binary, ["serve", parent, "--listen", listenAddress], { cwd: parent, env, stdio: ["ignore", "ignore", "inherit"] });
  for (let check = 0; check < 150; check++) {
    if (server.exitCode != null) throw new Error("The test .seikika exited");
    if (await fetch(live + "/readyz").then(r => r.ok).catch(() => false)) break;
    if (check === 149) throw new Error("The test .seikika did not become ready");
    await pause();
  }
  const forbidden = await fetch(live + "/v1/views/report");
  assert.equal(forbidden.status, 401);
  // Ready means the children were read; the core connectors that describe the portal itself
  // (docs/design/reserved-kinds.md) land in a later snapshot, so wait for the catalog to settle.
  let response, served;
  for (let check = 0; check < 150; check++) {
    response = await fetch(live + "/v1/views/report", { headers: { "x-seikika-user": "fixture" } });
    served = await response.json();
    if (JSON.stringify(served.catalog) === JSON.stringify(snapshot.catalog)) break;
    await pause();
  }
  assert.equal(response.headers.get("cache-control"), "private, no-store");
  for (const key of ["portalName", "branding", "catalog", "entities", "scorecards", "scores", "tracks", "campaigns", "actions", "children"]) {
    assert.deepEqual(served[key], snapshot[key], key);
  }

  browser = await launchChromium();
  for (const [url, isLive] of [[offline + "/", false], [live + "/report/?as=fixture", true]]) {
    const page = await browser.newPage({ viewport: { width: 390, height: 844 }, colorScheme: "light" });
    const errors = [];
    const writes = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("request", request => {
      if (request.method() === "GET") return;
      // The portal sends registered read operations as POSTs, including batches.
      if (request.method() === "POST" && new URL(request.url()).pathname === "/v1/graphql") {
        const reads = [request.postDataJSON()].flat();
        if (reads.length && reads.every(op => op.operationName && !op.query)) return;
      }
      writes.push(request.url());
    });
    // A federated kind lists like any other: cards or the grid, each entity naming its source.
    await page.goto(url + "#catalog/Workflow?view=cards");
    await page.getByRole("link", { name: "alpha workflow", exact: true }).waitFor();
    const cards = page.locator("#kind-list .kind-card");
    assert.equal(await cards.count(), 3);
    await cards.filter({ hasText: "alpha workflow" }).getByText("Child portal · alpha portal", { exact: true }).waitFor();
    const scopeButton = page.locator(".report-scope-button");
    const scopeTree = page.getByRole("tree", { name: "Scope" });
    await scopeButton.click();
    await scopeTree.locator(`[data-value='child:["alpha"]']:is([role="button"], [role="treeitem"]:not([aria-expanded]))`).click();
    await waitForCount(cards, 1);
    await page.reload();
    await scopeButton.filter({ hasText: "alpha portal" }).waitFor();
    await waitForCount(cards, 1);
    await page.getByRole("heading", { name: "parent portal", exact: true, level: 1 }).waitFor();
    await page.locator(".seikika-report[data-brand-accent]").waitFor();
    assert.equal(await page.locator(".sk-shell-bar").evaluate(bar => getComputedStyle(bar).borderBlockEndColor), "rgb(99, 91, 255)");
    await scopeButton.click();
    await scopeTree.locator('[data-value="__all__"]:is([role="button"], [role="treeitem"]:not([aria-expanded]))').click();
    await waitForCount(cards, 3);
    // An older link grouped by source opens the grid grouped by the Source column.
    await page.goto(url + "#catalog/Workflow?group=repository");
    const groups = page.locator("#kind-list .group-label > button");
    await groups.first().waitFor();
    assert.equal(await groups.count(), 3);
    await page.goto(url + "#catalog/Workflow?view=cards");
    await page.getByRole("combobox", { name: "Catalog source" }).selectOption({ label: "Child portal · alpha portal" });
    await waitForCount(cards, 1);
    assert.match(new URL(page.url()).hash, /[?&]source=/);
    await page.getByRole("link", { name: "alpha workflow", exact: true }).click();
    await page.getByText("alpha catalog data", { exact: true }).waitFor();
    await showSections(page);
    await page.getByRole("tab", { name: /Campaigns/ }).click();
    await page.getByRole("searchbox", { name: "Search campaigns" }).waitFor();
    await page.evaluate(() => location.hash = "campaign/" + encodeURIComponent("@alpha/zizmor"));
    await page.getByRole("heading", { name: "Resolve zizmor findings · Child portal · alpha portal", exact: true }).waitFor();
    await page.getByText("zizmor findings require review", { exact: false }).first().waitFor();
    const body = page.locator("#report-body");
    const alphaCampaign = await body.innerText();
    // The campaigns page is every campaign's one list, each child's campaign named with its source.
    const allCampaigns = body.getByRole("link", { name: /^All (meta-standard )?campaigns$/ });
    await allCampaigns.click();
    await body.getByRole("link", { name: /Resolve zizmor findings · Child portal · alpha portal/ }).first().click();
    await page.getByRole("heading", { name: "Resolve zizmor findings · Child portal · alpha portal", exact: true }).waitFor();
    assert.equal(await body.innerText(), alphaCampaign);
    await allCampaigns.click();
    await body.getByRole("link", { name: /Resolve zizmor findings · Child portal · beta portal/ }).first().click();
    await page.getByRole("heading", { name: "Resolve zizmor findings · Child portal · beta portal", exact: true }).waitFor();
    assert.equal(await body.getByText("zizmor findings require review", { exact: false }).count(), 0);
    await showSections(page);
    await page.getByRole("tab", { name: /Tracks/ }).click();
    await page.getByText("Workflow security · Child portal · beta portal", { exact: true }).filter({ visible: true }).first().waitFor();
    await showSections(page);
    await page.getByRole("tab", { name: isLive ? "Create and request" : /Actions/ }).click();
    const actionPicker = page.getByRole("combobox", { name: /^Action/ });
    // The portal's own action: a server runs a child's only when the child names a `federation.runner`.
    if (isLive) {
      const listed = page.locator(".action-list");
      await listed.getByRole("link", { name: "Review workflow · Child portal · alpha portal" }).waitFor();
      await listed.getByRole("link", { name: "Review workflow · Local · parent portal" }).click();
    } else await actionPicker.locator("option").filter({ hasText: "Child portal · alpha portal" }).waitFor({ state: "attached" });
    if (!isLive) await actionPicker.selectOption({ label: "review-workflow · Child portal · alpha portal" });
    await page.getByLabel("Reviewer notes", { exact: false }).fill("Do not run this fixture.");
    await page.getByRole("combobox", { name: /Review team/ }).selectOption("security");
    await page.getByRole("button", { name: "Preview action" }).click();
    await page.getByRole("heading", { name: "Review request" }).waitFor();
    const send = page.getByRole("button", { name: /^(Submit for approval|Run action|Open review proposal)$/ });
    if (isLive) assert.equal(await send.isEnabled(), true);
    else assert.equal(await send.count(), 0);
    assert.equal(writes.length, isLive ? 1 : 0);
    if (isLive) {
      const payloads = [];
      const again = () => page.getByRole("button", { name: "Change answers" }).click();
      await page.route("**/v1/actions/*/previews", async route => {
        payloads.push(route.request().postDataJSON());
        if (payloads.length === 3) await new Promise(resolve => setTimeout(resolve, 500));
        const response = payloads.length === 1
          ? { confirm_token: "blocked", blockers: ["Resolve ownership"], warnings: ["Check access"], executor_preview: true, approval: { required: true, approvers: ["group:security"] },
              executor: "seikika", postcondition: null,
              child: { executor: "command", executor_preview: false, postcondition: { check: "entity.findings == 0", within: "30s" } } }
          : payloads.length < 4 ? { confirm_token: "ready", effects: "Ready" } : { detail: "Preview unavailable" };
        await route.fulfill({ status: payloads.length === 4 ? 503 : 200, json: response });
      });
      await again();
      await page.getByRole("button", { name: "Preview action" }).click();
      await page.getByRole("heading", { name: "Blockers" }).waitFor();
      assert.equal(await send.isEnabled(), false);
      assert.equal(await page.getByRole("heading", { name: "Warnings" }).count(), 1);
      await page.getByText("The executor did not provide a preview of its effects.").waitFor();
      await page.getByRole("heading", { name: "What the portal will verify" }).waitFor();
      await page.getByText("The exact check", { exact: true }).click();
      await page.getByText("entity.findings == 0", { exact: true }).waitFor();
      await page.getByText("Approval required", { exact: true }).waitFor();
      await page.getByText("Approvers: security", { exact: true }).waitFor();
      assert.equal(Object.hasOwn(payloads[0].inputs, "notify"), false);
      await again();
      await page.getByLabel("Notify team").selectOption("false");
      await page.getByRole("button", { name: "Preview action" }).click();
      await page.getByText("Ready", { exact: true }).waitFor();
      assert.equal(payloads[1].inputs.notify, false);
      assert.equal(await send.isEnabled(), true);
      await page.route("**/v1/actions/*/runs", route => route.fulfill({ status: 202, json: { id: "run-example", state: "awaiting_approval", pending_approvers: ["group:security"] } }));
      await page.route("**/v1/runs/run-example", route => route.fulfill({ json: { id: "run-example", state: "failed", error: "Executor could not connect" } }));
      await send.click();
      // The page follows the run without being asked.
      await page.locator(".run-progress").getByText("It failed", { exact: true }).waitFor();
      await page.getByText("Executor could not connect", { exact: true }).waitFor();
      await page.getByRole("button", { name: "Request something else" }).click();
      await page.getByLabel("Reviewer notes", { exact: false }).fill("A new review.");
      await page.getByRole("combobox", { name: /Review team/ }).selectOption("security");
      await page.getByRole("button", { name: "Preview action" }).click();
      await page.getByText("Preparing preview…").waitFor();
      await page.getByText("Ready", { exact: true }).waitFor();
      await again();
      await page.getByRole("button", { name: "Preview action" }).click();
      await page.getByRole("alert").getByText("Preview unavailable").waitFor();
      assert.equal(await send.count(), 0);
    }
    assert.deepEqual(errors, []);
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
    await page.close();
  }
  const handoff = await browser.newPage();
  try {
    const record = { id: "run-forwarded", action: "review-workflow", entity: "portal:alpha", state: "proposed" };
    await handoff.route("**/v1/runs/run-forwarded", route => route.fulfill({ json: record }));
    await handoff.route("**/v1/runs?*", route => {
      assert.equal(new URL(route.request().url()).searchParams.get("entity"), record.entity);
      return route.fulfill({ json: { runs: [record] } });
    });
    const scope = "@alpha/workflow:ci";
    await handoff.goto(live + "/report/?as=fixture#actions?" + new URLSearchParams({ entity: scope, run: record.id }));
    await handoff.getByText("Run metadata", { exact: true }).waitFor();
    await handoff.getByRole("link", { name: "Run history" }).click();
    await handoff.getByRole("link", { name: "review-workflow · portal:alpha" }).click();
    await handoff.getByText("Run metadata", { exact: true }).waitFor();
    await handoff.getByRole("link", { name: "Available actions" }).click();
    await handoff.getByRole("link", { name: "Actions for everything", exact: true }).waitFor();
    assert.equal(new URLSearchParams(new URL(handoff.url()).hash.split("?")[1]).get("entity"), scope);
  } finally { await handoff.close(); }
  await checkPortalActionRuns(browser, binary);
  const page = await browser.newPage();
  page.setDefaultTimeout(15_000);
  const ids = Array.from({ length: 51 }, (_, index) => "repo:" + index);
  const child = { key: "app", title: "App", report: { portal: "App", scores: {}, scorecards: {}, catalog: {} } };
  let pending = false;
  await page.route("**/v1/views/report?*", route => {
    const report = { portal: "Search fixture", viewer: "reader", snapshot: 1, scores: {}, scorecards: {},
      organization: "org", catalog: { Repository: ids }, children: pending ? [] : [child],
      entityOverview: Object.fromEntries(ids.map((id, index) => [id, { title: "Match " + id,
        repository: index === 50 ? "org/last" : "org/first" }])) };
    if (pending) report.federationStatus = { pending: true, code: "pending", detail: "Loading children" };
    pending = false;
    return route.fulfill({ json: report });
  });
  await page.route("**/v1/graphql", route => {
    const { operationName, variables } = route.request().postDataJSON();
    if (operationName !== "Search") return route.continue();
    const next = variables.cursor;
    const entities = { items: (next ? ids.slice(50) : ids.slice(0, 50)).map(id =>
      ({ id, fields: { title: "Match " + id } })), snapshot: 1, next_cursor: next ? null : "50" };
    return route.fulfill({ headers: { "x-seikika-snapshot": "1" }, json: { data: { entities } } });
  });
  await page.goto(live + "/report/?as=fixture#search?q=Match");
  const tree = page.getByRole("tree", { name: "Scope" });
  const pick = value => tree.locator(`[data-value='${value}']:is([role="button"], [role="treeitem"]:not([aria-expanded]))`);
  await pick("repository:org/last").click();
  const results = page.getByRole("region", { name: "Search results" });
  await results.getByRole("link", { name: "Match repo:50", exact: true }).waitFor();
  assert.equal(await results.locator("tbody tr:not(.pad)").count(), 1);
  await pick('child:["app"]').click();
  await showSections(page);
  await page.getByRole("tab", { name: /^Catalog/ }).click();
  pending = true;
  await page.reload();
  await tree.locator(`[aria-selected="true"][data-value='child:["app"]']`).waitFor();
  await page.close();
  console.log("Offline and hosted federation parity, scoped pagination and scope restoration passed.");
} finally {
  await browser?.close();
  if (server?.pid && server.exitCode == null) {
    await new Promise(resolve => { server.once("exit", resolve); server.kill(); });
  }
  if (site) await new Promise(resolve => site.close(resolve));
  await rm(directory, { recursive: true, force: true });
}
