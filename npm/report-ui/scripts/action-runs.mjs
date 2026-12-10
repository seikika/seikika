// Exercise actions through the compiled portal with independent browser identities.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchChromium } from "./chromium.mjs";

const action = { name: "restore-release", description: "Restore the requested payments release.", kind: "Service",
  permission: "can_run_actions", approval: "['user:bob']", unverified: true,
  inputs: { type: "object", required: ["release"], properties: {
    release: { type: "string", title: "Release", enum: ["v41", "v40"] },
  } },
  executor: { type: "command", preview: true,
    run: `if [ "$SEIKIKA_PHASE" = preview ]; then printf '[{"resource":"payments","target":"%s"}]\\n' "$SEIKIKA_INPUT_RELEASE"; else printf 'accepted'; fi` },
};
const manifest = { apiVersion: "seikika.com/v1alpha1",
  portal: { name: "payments", owner: "group:platform", seikika: "0.2" },
  connectors: [{ name: "records", package: "fixture", runtime: "remote", records: ["service"] }],
  kinds: [{ name: "Service", identityFrom: ["connector:records"], fields: { title: { type: "string" } },
    sources: { default: ["connector:records"] }, map: [{ from: "records/service", id: "record.id", set: "{'title': record.title}" }] }],
  actions: [action],
};

async function localPort() {
  const socket = createServer();
  await new Promise((ok, fail) => socket.once("error", fail).listen(0, "127.0.0.1", ok));
  const port = socket.address().port;
  await new Promise(ok => socket.close(ok));
  return port;
}

async function firstRequest(browser, origin, release = "v41") {
  const ann = await browser.newPage({ viewport: { width: 390, height: 844 } });
  try {
    await ann.goto(origin + "/report/?as=ann#actions?entity=service%3Apayments");
    await ann.getByLabel("Release (required)", { exact: false }).selectOption(release);
    const submit = ann.getByRole("button", { name: "Submit for approval" });
    assert.equal(await submit.count(), 0);
    await ann.getByRole("button", { name: "Preview action" }).click();
    const preview = ann.getByRole("heading", { name: "Review request" });
    await ann.getByText("Approvers: user:bob", { exact: true }).waitFor();
    assert.ok(await preview.evaluate(element => document.activeElement === element));
    await ann.getByLabel("Release (required)", { exact: false }).selectOption(release === "v41" ? "v40" : "v41");
    await ann.getByText("Selection updated. Preview again to review the new request.").waitFor();
    assert.equal(await submit.count(), 0);
    await ann.getByLabel("Release (required)", { exact: false }).selectOption(release);
    await ann.getByRole("button", { name: "Preview action" }).click();
    await submit.click();
    await ann.getByRole("link", { name: "Open run details" }).click();
    await ann.getByRole("heading", { name: "Run timeline" }).waitFor();
    const view = ann.getByRole("region", { name: action.name });
    await view.getByText("Awaiting approval", { exact: true }).first().waitFor();
    await view.locator("section").filter({ has: ann.getByRole("heading", { name: "Requested changes", exact: true }) })
      .getByText(release, { exact: true }).waitFor();
    const href = new URL(ann.url()).hash;
    const runId = new URLSearchParams(href.split("?")[1]).get("run");
    assert.ok(runId?.startsWith("run_"));
    assert.equal(new URLSearchParams(href.split("?")[1]).get("entity"), "service:payments");
    await ann.reload();
    await view.getByText(runId, { exact: true }).waitFor();
    assert.equal(await view.getByRole("button", { name: "Approve", exact: true }).count(), 0);
    assert.ok(await ann.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await ann.getByRole("link", { name: "Run history" }).click();
    await ann.locator(".action-run-list a").and(ann.locator(`a[href="${href}"]`)).click();
    assert.equal(new URL(ann.url()).hash, href);
    return href;
  } catch (error) {
    console.error(await ann.locator("body").innerText());
    throw error;
  } finally { await ann.close(); }
}

async function reviewRun(browser, origin, href, choice) {
  const reviewer = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  try {
    await reviewer.goto(origin + "/report/?as=bob" + href);
    await reviewer.getByRole("heading", { name: "Review request" }).waitFor();
    await reviewer.getByRole("button", { name: choice, exact: true }).click();
    await reviewer.getByLabel("Decision note (optional)").fill("Checked the requested release.");
    const confirm = choice === "Approve" ? "Confirm approval" : "Confirm rejection";
    await reviewer.getByRole("button", { name: confirm }).click();
    await reviewer.getByText(choice === "Approve" ? "Approval recorded." : "Rejection recorded.", { exact: true }).waitFor();
    await reviewer.locator(".action-state").filter({ hasText: choice === "Approve" ? /Unverified/ : /Rejected/ }).waitFor();
    assert.equal(await reviewer.getByRole("heading", { name: "Review request" }).count(), 0);
  } catch (error) {
    console.error(await reviewer.locator(".action-run-view").innerText());
    throw error;
  } finally { await reviewer.close(); }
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
    const headers = { "content-type": "application/json", "x-seikika-user": "ann", "x-seikika-connector": "records" };
    for (let i = 0; i < 150; i++) {
      if (server.exitCode != null) throw new Error("Portal exited during startup");
      if (await fetch(origin + "/readyz").then(r => r.ok).catch(() => false)) break;
      await new Promise(ok => setTimeout(ok, 100));
    }
    const record = { type: "record", kind: "service", externalId: "service:payments",
      data: { id: "service:payments", title: "Payments" } };
    const result = await fetch(origin + "/v1/ingest", { method: "POST", headers, body: JSON.stringify([record]) });
    assert.equal(result.status, 202);
    const { input_version: version } = await result.json();
    assert.equal((await fetch(origin + "/v1/entities/service:payments?min_snapshot=" + version, { headers })).status, 200);
    await reviewRun(browser, origin, await firstRequest(browser, origin), "Approve");
    await reviewRun(browser, origin, await firstRequest(browser, origin, "v40"), "Reject");
    console.log("Portal action submission, durable handoff, run history, approval and rejection passed.");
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
