// Exercise actions through the compiled portal with independent browser identities.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchChromium } from "./chromium.mjs";
import { waitForCount } from "./browser-wait.mjs";

const axe = await readFile(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");

async function checkActionAccessibility(page) {
  // DevTools evaluates the test harness without changing the portal's Content Security Policy.
  await page.evaluate(axe);
  const violations = await page.evaluate(async () => {
    const result = await window.axe.run(".report-actions");
    return result.violations.filter(item => ["serious", "critical"].includes(item.impact)).map(item => item.id);
  });
  assert.deepEqual(violations, []);
}

const action = { name: "restore-release", description: "Restore the requested payments release.", kind: "Service",
  permission: "can_run_actions", approval: "['user:bob']",
  expect: { postcondition: "entity.release == inputs.release && entity.healthy == inputs.release", within: "30s" },
  inputs: { type: "object", required: ["release"], properties: {
    release: { type: "string", title: "Release", enum: ["v41", "v40", "v39"] },
  } },
  executor: { type: "command", preview: true,
    run: `if [ "$SEIKIKA_PHASE" = preview ]; then printf '[{"resource":"payments","target":"%s"}]\\n' "$SEIKIKA_INPUT_RELEASE"; else printf 'accepted'; fi` },
};
/** The page names the run as a reader would say it. */
const readable = (name) => name.replaceAll("-", " ").replace(/^./, (letter) => letter.toUpperCase());
const manifest = { apiVersion: "seikika.com/v1alpha1",
  portal: { name: "payments", owner: "group:platform", seikika: "0.2" },
  connectors: [{ name: "records", package: "fixture", runtime: "remote", records: ["service"] }],
  kinds: [{ name: "Service", identityFrom: ["connector:records"], fields: { title: { type: "string" }, release: { type: "string" }, healthy: { type: "string" } },
    sources: { default: ["connector:records"] }, map: [{ from: "records/service", id: "record.id", set: "record" }] }],
  actions: [action, { ...action, name: "review-release", description: "Inspect the current rollout plan." }],
};

async function localPort() {
  const socket = createServer();
  await new Promise((ok, fail) => socket.once("error", fail).listen(0, "127.0.0.1", ok));
  const port = socket.address().port;
  await new Promise(ok => socket.close(ok));
  return port;
}

async function publish(origin, release, healthy) {
  const headers = { "content-type": "application/json", "x-seikika-user": "ann", "x-seikika-connector": "records" };
  const record = { type: "record", kind: "service", externalId: "service:payments",
    data: { id: "service:payments", title: "Payments", release, healthy } };
  const result = await fetch(origin + "/v1/ingest", { method: "POST", headers, body: JSON.stringify([record]) });
  assert.equal(result.status, 202);
  const { input_version: version } = await result.json();
  const observed = await fetch(origin + "/v1/entities/service:payments?min_snapshot=" + version, { headers });
  assert.equal(observed.status, 200);
  const { fields } = await observed.json();
  assert.equal(fields.release, release);
  assert.equal(fields.healthy, healthy);
  const snapshot = observed.headers.get("x-seikika-snapshot");
  assert.ok(snapshot, "entity response identifies its publication");
  return snapshot;
}

async function discoverAction(browser, origin) {
  const requester = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  try {
    await requester.goto(origin + "/report/?as=ann#actions");
    // Each action says what it does before anybody chooses one.
    await requester.locator(".action-list li").filter({ hasText: "Inspect the current rollout plan." }).getByRole("link", { name: "Review release" }).click();
    await requester.getByRole("heading", { name: "Review release", level: 2 }).waitFor();
    await requester.getByText("Inspect the current rollout plan.", { exact: true }).first().waitFor();
    await requester.getByText("How this action is defined", { exact: true }).click();
    await requester.getByText("can_run_actions", { exact: true }).waitFor();
    await requester.getByRole("link", { name: "All actions", exact: true }).click();
    await requester.getByRole("heading", { name: "Create and request" }).waitFor();
  } finally { await requester.close(); }
}

async function firstRequest(browser, origin, release = "v41") {
  const ann = await browser.newPage({ viewport: { width: 390, height: 844 } });
  try {
    await ann.goto(origin + "/report/?as=ann&return_hint=local-only#overview");
    await ann.getByRole("link", { name: "Software guide" }).click();
    const payments = ann.locator(".guide li").filter({hasText:"Payments"});
    await payments.getByRole("link", { name: "Preview actions" }).click();
    await ann.locator(".action-target-bar").getByRole("link", { name: "Payments", exact: true }).waitFor();
    await ann.locator(".action-list").getByRole("link", { name: readable(action.name), exact: true }).click();
    const releaseInput = ann.getByLabel("Release (required)", { exact: false });
    await releaseInput.waitFor();
    assert.equal(await ann.getByRole("combobox", { name: "Target", exact: true }).count(), 0);
    assert.equal(await releaseInput.getAttribute("aria-required"), "true");
    const previewButton = ann.getByRole("button", { name: "Preview action" });
    await previewButton.press("Enter");
    const problem = ann.getByText("Choose a value for Release.", { exact: true });
    await problem.waitFor();
    assert.ok(await releaseInput.evaluate(element => document.activeElement === element));
    assert.equal(await releaseInput.getAttribute("aria-invalid"), "true");
    assert.ok((await releaseInput.getAttribute("aria-describedby")).split(" ").includes(await problem.getAttribute("id")));
    await releaseInput.selectOption(release);
    await problem.waitFor({ state: "hidden" });
    const submit = ann.getByRole("button", { name: "Submit for approval" });
    assert.equal(await submit.count(), 0);
    await ann.getByRole("button", { name: "Preview action" }).click();
    const preview = ann.getByRole("heading", { name: "Review request" });
    await ann.getByText("Approvers: bob", { exact: true }).waitFor();
    assert.ok(await preview.evaluate(element => document.activeElement === element));
    const entered = ann.locator(".action-answers");
    assert.equal(await entered.locator("dd").innerText(), release);
    await ann.getByRole("heading", { name: "What the portal will verify" }).waitFor();
    await ann.getByText("The exact check", { exact: true }).click();
    await ann.getByText("entity.release == inputs.release && entity.healthy == inputs.release", { exact: true }).waitFor();
    await ann.getByRole("button", { name: "Change answers" }).click();
    assert.equal(await releaseInput.inputValue(), release, "the form kept the answers");
    await releaseInput.selectOption(release === "v41" ? "v40" : "v41");
    await waitForCount(entered, 0);
    await waitForCount(submit, 0);
    await ann.getByLabel("Release (required)", { exact: false }).selectOption(release);
    await ann.getByRole("button", { name: "Preview action" }).click();
    await submit.press("Enter");
    const progress = ann.locator(".run-progress");
    const receipt = progress.getByText("Waiting for approval", { exact: true });
    await receipt.waitFor();
    assert.ok(await receipt.evaluate(element => document.activeElement === element));
    await progress.getByText("Waiting for bob. Nothing has changed yet.").waitFor();
    assert.equal(await ann.getByRole("button", { name: "Preview action" }).count(), 0, "the sent form is out of reach");
    assert.equal(await progress.locator("dd").innerText(), release);
    await ann.getByRole("link", { name: "Open run details" }).press("Enter");
    await ann.getByRole("heading", { name: "Run timeline" }).waitFor();
    const view = ann.getByRole("region", { name: readable(action.name) });
    await view.getByText("Awaiting approval", { exact: true }).first().waitFor();
    await view.locator("section").filter({ has: ann.getByRole("heading", { name: "Requested changes", exact: true }) })
      .getByText(release, { exact: true }).waitFor();
    const href = new URL(ann.url()).hash;
    const runId = new URLSearchParams(href.split("?")[1]).get("run");
    assert.ok(runId?.startsWith("run_"));
    assert.equal(new URLSearchParams(href.split("?")[1]).get("entity"), "service:payments");
    await ann.reload();
    await view.getByText("Run metadata", { exact: true }).click();
    await view.getByText(runId, { exact: true }).waitFor();
    await ann.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    await view.getByRole("button", { name: "Copy run link" }).click();
    await view.getByText("Run link copied.").waitFor();
    const shared = new URL(await ann.evaluate(() => navigator.clipboard.readText()));
    assert.equal(shared.search, "");
    assert.equal(shared.hash, href);
    assert.equal(await view.getByRole("button", { name: "Approve", exact: true }).count(), 0);
    assert.ok(await ann.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await checkActionAccessibility(ann);
    await ann.getByRole("link", { name: "Run history" }).click();
    await ann.getByLabel("Status or requester").selectOption("awaiting_approval");
    await ann.getByLabel("Find runs").fill("unmatched");
    await ann.getByText("No runs match these filters.").waitFor();
    await ann.getByLabel("Find runs").fill(runId);
    await ann.locator(".action-run-list a").and(ann.locator(`a[href="${href}"]`)).click();
    assert.equal(new URL(ann.url()).hash, href);
    return href;
  } catch (error) {
    console.error(await ann.locator("body").innerText());
    throw error;
  } finally { await ann.close(); }
}

/** New portal data keeps the form a reader fills in, and the answer to a request they already sent. */
async function dataArrivesMeanwhile(browser, origin) {
  const ann = await browser.newPage();
  try {
    await ann.goto(origin + "/report/?as=ann#actions?entity=" + encodeURIComponent("service:payments"));
    await ann.locator(".action-list").getByRole("link", { name: readable(action.name), exact: true }).click();
    const release = ann.getByLabel("Release (required)", { exact: false });
    await release.selectOption("v39");
    const update = ann.getByRole("button", { name: /Newer data|Updating data/ });
    await publish(origin, "v42", "v40");
    await update.click({ timeout: 20_000 });
    await update.waitFor({ state: "detached" });
    assert.equal(await release.inputValue(), "v39");

    await publish(origin, "v42", "v42");
    await update.waitFor({ timeout: 20_000 });
    let answerNow;
    const held = new Promise(ok => { answerNow = ok; });
    await ann.route("**/previews", async (route) => { await held; await route.continue(); });
    await ann.getByRole("button", { name: "Preview action" }).click();
    await update.click();
    await update.waitFor({ state: "detached" });
    answerNow();
    await ann.getByRole("heading", { name: "Review request" }).waitFor();
    assert.equal(await release.inputValue(), "v39");
  } finally { await ann.close(); }
}

async function reviewRun(browser, origin, href, choice) {
  const reviewer = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  try {
    await reviewer.goto(origin + "/report/?as=bob" + href);
    await reviewer.getByRole("heading", { name: "Review request" }).waitFor();
    await checkActionAccessibility(reviewer);
    await reviewer.getByRole("button", { name: choice, exact: true }).click();
    await reviewer.getByLabel("Decision note (optional)").fill("Checked the requested release.");
    const confirm = choice === "Approve" ? "Confirm approval" : "Confirm rejection";
    await reviewer.getByRole("button", { name: confirm }).click();
    await reviewer.getByText(choice === "Approve" ? "Approval recorded." : "Rejection recorded.", { exact: true }).waitFor();
    if (choice === "Approve") {
      const incomplete = await publish(origin, "v42", "v41");
      const id = new URLSearchParams(href.split("?")[1]).get("run");
      const reload = reviewer.waitForResponse(response => new URL(response.url()).pathname === "/v1/runs/" + id && response.ok());
      await reviewer.getByRole("button", { name: "Refresh run" }).click();
      assert.notEqual((await (await reload).json()).state, "succeeded");
      const complete = await publish(origin, "v41", "v41");
      assert.notEqual(incomplete, complete);
      await reviewer.getByText("Target condition observed", { exact: true }).waitFor();
      const observed = reviewer.locator("dt").filter({ hasText: /^Observed snapshot$/ }).locator("xpath=following-sibling::dd[1]");
      await observed.getByText(complete, { exact: true }).waitFor();
    }
    await reviewer.locator(".action-state").filter({ hasText: choice === "Approve" ? /^Succeeded$/ : /^Rejected$/ }).waitFor();
    assert.equal(await reviewer.getByRole("heading", { name: "Review request" }).count(), 0);
  } catch (error) {
    console.error(await reviewer.locator(".action-run-view").innerText());
    throw error;
  } finally { await reviewer.close(); }
}

async function withdrawRun(browser, origin, href) {
  const ann = await browser.newPage();
  const bob = await browser.newPage();
  try {
    await bob.goto(origin + "/report/?as=bob" + href);
    await bob.getByRole("button", { name: "Approve", exact: true }).click();
    await bob.getByLabel("Decision note (optional)").fill("Review in progress");
    await ann.goto(origin + "/report/?as=ann" + href);
    await ann.getByRole("button", { name: "Cancel run" }).click();
    await ann.getByText("Cancelling withdraws this request from approval.").waitFor();
    await ann.getByRole("button", { name: "Confirm cancellation" }).click();
    await ann.getByText("Cancellation recorded.", { exact: true }).waitFor();
    await ann.locator(".action-state").filter({ hasText: /^Cancelled$/ }).waitFor();
    await bob.getByRole("button", { name: "Refresh run" }).click();
    await bob.locator(".action-state").filter({ hasText: /^Cancelled$/ }).waitFor();
    assert.equal(await bob.getByLabel("Decision note (optional)").count(), 0);
    assert.equal(await bob.getByRole("button", { name: "Confirm approval" }).count(), 0);
    assert.equal(await bob.getByText("Executor finished", { exact: true }).count(), 0);
  } finally {
    await ann.close();
    await bob.close();
  }
}

export async function checkPortalActionRuns(browser, binary) {
  const work = await mkdtemp(join(tmpdir(), "portal-action-ux-"));
  const port = await localPort();
  const origin = "http://127.0.0.1:" + port;
  let server;
  try {
    await writeFile(join(work, "seikika.yaml"), JSON.stringify(manifest));
    const env = { ...process.env, SEIKIKA_STATE_DIR: join(work, "state"), SEIKIKA_AUTH_MODE: "dev", SEIKIKA_CONNECTORS: "off" };
    delete env.DATABASE_URL;
    server = spawn(resolve(binary), ["serve", ".", "--listen", "127.0.0.1:" + port], { cwd: work, env, stdio: "inherit" });
    for (let i = 0; i < 150; i++) {
      if (server.exitCode != null) throw new Error("Portal exited during startup");
      if (await fetch(origin + "/readyz").then(r => r.ok).catch(() => false)) break;
      await new Promise(ok => setTimeout(ok, 100));
    }
    await publish(origin, "v42", "v42");
    await discoverAction(browser, origin);
    await dataArrivesMeanwhile(browser, origin);
    await reviewRun(browser, origin, await firstRequest(browser, origin), "Approve");
    await reviewRun(browser, origin, await firstRequest(browser, origin, "v40"), "Reject");
    await withdrawRun(browser, origin, await firstRequest(browser, origin, "v39"));
    console.log("Portal action submission, durable handoff, run history, approval, observed verification, rejection and cancellation passed.");
  } finally {
    if (server?.pid && server.exitCode == null && server.signalCode == null) {
      await new Promise(ok => { server.once("exit", ok); server.kill(); });
    }
    await rm(work, { recursive: true, force: true });
  }
}
if (import.meta.main) {
  const browser = await launchChromium();
  try { await checkPortalActionRuns(browser, process.env.SEIKIKA_BIN ?? "target/debug/seikika"); }
  finally { await browser.close(); }
}
