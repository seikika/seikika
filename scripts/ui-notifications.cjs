// Acceptance check of the portal's inbox against the built CLI and its embedded UI: an approval
// arrives, is given and goes; the requester hears how the run ended; a connector's message is text.
// Run from a checkout with: node scripts/ui-notifications.cjs [seikika-binary] [screenshot-directory]
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { mkdtemp, rm, writeFile } = require("node:fs/promises");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "..");
const entity = "repo:sample";
const manifest = {
  apiVersion: "seikika.com/v1alpha1",
  portal: { name: "inbox-check", owner: "group:maintainers", seikika: "0.1" },
  connectors: [{ name: "pager", package: "fixture", runtime: "remote", records: ["repo"], notify: true }],
  kinds: [{ name: "Repo", identityFrom: ["connector:pager"], fields: { title: { type: "string" } },
    sources: { default: ["connector:pager"] },
    map: [{ from: "pager/repo", id: "'repo:' + record.name", set: "{'title': record.name}" }] }],
  actions: [{ name: "restart", kind: "Repo", description: "Restart the sample", unverified: true,
    inputs: { type: "object", properties: {} }, approval: "['user:bob']",
    executor: { type: "command", run: "true" } }],
};

async function availablePort() {
  const listener = net.createServer();
  return new Promise((resolve, reject) => {
    listener.on("error", reject);
    listener.listen(0, "127.0.0.1", () => {
      const { port } = listener.address();
      listener.close(() => resolve(port));
    });
  });
}

async function ready(url, server) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (server.exitCode !== null) throw Error("Portal exited before becoming ready");
    if (await fetch(url + "/readyz").then(r => r.ok).catch(() => false)) return;
    await delay(100);
  }
  throw Error("Portal readiness deadline elapsed");
}

async function journey(url, browser, screenshots) {
  const post = async (route, body, headers) => {
    const response = await fetch(url + route, { method: "POST", body: JSON.stringify(body),
      headers: { "content-type": "application/json", ...headers } });
    assert(response.ok, route + " answered " + response.status + ": " + await response.clone().text());
    return response.json();
  };
  const ann = { "x-seikika-user": "ann" };
  const send = messages => post("/v1/ingest", messages, { "x-seikika-connector": "pager" });
  const { input_version: version } = await send([
    { type: "record", kind: "repo", externalId: entity, data: { name: "sample" } },
  ]);
  const seen = await fetch(`${url}/v1/entities/${entity}?min_snapshot=${version}`, { headers: ann });
  assert.equal(seen.status, 200);
  const markup = "<img src=x onerror=\"document.title='owned'\"> Sample is slow";
  await send([{ type: "notification", id: "incident-1", entity, title: markup, to: ["user:bob"],
    body: "First line\n[not a link](https://evil.example)", severity: "critical", link: "https://status.example/1" }]);
  const { confirm_token: token } = await post("/v1/actions/restart/previews", { entity, inputs: {} }, ann);
  await post("/v1/actions/restart/runs", { entity, inputs: {}, confirm_token: token }, ann);

  const open = async user => {
    const context = await browser.newContext({ deviceScaleFactor: 2, viewport: { width: 1100, height: 760 } });
    const page = await context.newPage();
    await page.goto(`${url}/report?as=${user}`);
    return page;
  };
  const shot = async (page, name) => {
    if (!screenshots) return;
    await page.evaluate(() => Promise.all(document.getAnimations().map(a => a.finished.catch(() => {}))));
    await page.screenshot({ path: path.join(screenshots, name + ".png") });
  };
  const inbox = page => page.getByRole("region", { name: "Notifications", exact: true });

  const bob = await open("bob");
  await bob.getByRole("link", { name: "Notifications, 2 unread" }).click();
  await inbox(bob).getByText(markup, { exact: true }).waitFor();
  assert.equal(await inbox(bob).locator("img").count(), 0);
  assert.equal(await inbox(bob).getByRole("link", { name: /not a link/ }).count(), 0);
  await inbox(bob).getByRole("link", { name: "Open on status.example" }).waitFor();
  await inbox(bob).getByText("Sent by pager").waitFor();
  await shot(bob, "inbox");
  await bob.setViewportSize({ width: 390, height: 760 });
  assert(await bob.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "scrolls sideways on a phone");
  await shot(bob, "inbox-phone");
  await bob.setViewportSize({ width: 1100, height: 760 });

  await inbox(bob).getByRole("button", { name: "Mute pager" }).click();
  await bob.getByRole("link", { name: "Notifications, 1 unread" }).waitFor();
  await inbox(bob).getByRole("link", { name: "Settings" }).click();
  await inbox(bob).getByRole("button", { name: "Unmute pager" }).waitFor();
  assert.equal(await inbox(bob).getByRole("checkbox").count(), 0, "this portal sends no email");
  await shot(bob, "settings");
  await inbox(bob).getByRole("button", { name: "Unmute pager" }).click();
  await inbox(bob).getByText("You have not muted anyone.").waitFor();
  await inbox(bob).getByRole("link", { name: "Unread" }).click();
  await bob.getByRole("link", { name: "Notifications, 2 unread" }).waitFor();

  await inbox(bob).getByRole("button", { name: "Mark as read: " + markup }).click();
  await bob.getByRole("link", { name: "Notifications, 1 unread" }).waitFor();
  await inbox(bob).getByRole("link", { name: "restart on repo:sample needs your approval" }).click();
  await bob.getByRole("button", { name: "Approve", exact: true }).click();
  await bob.locator("form button[type=submit]").filter({ hasText: /approv/i }).click();
  await bob.getByText(/unverified/i).first().waitFor();
  await bob.goto(url + "/report?as=bob#notifications?view=all");
  await bob.reload();
  await inbox(bob).getByText(markup, { exact: true }).waitFor();
  assert.equal(await inbox(bob).getByText(/needs your approval/).count(), 0, "a given approval no longer waits");

  const requester = await open("ann");
  await requester.getByRole("link", { name: "Notifications, 1 unread" }).click();
  await inbox(requester).getByText(/^restart on repo:sample finished/).waitFor();
  await inbox(requester).getByRole("button", { name: "Mark all as read" }).click();
  await requester.getByRole("link", { name: "Notifications", exact: true }).waitFor();
  // The address that a message outside the portal links to.
  await requester.goto(url + "/#notifications");
  await inbox(requester).getByText("You have read everything.").waitFor();
  assert.equal(await requester.getByRole("link", { name: /unread/ }).count(), 0);
}

async function run() {
  const work = await mkdtemp(path.join(os.tmpdir(), "seikika-inbox-"));
  let server;
  let browser;
  try {
    const environment = { ...process.env };
    delete environment.DATABASE_URL;
    await writeFile(path.join(work, "seikika.yaml"), JSON.stringify(manifest));
    const address = "127.0.0.1:" + await availablePort();
    server = spawn(process.argv[2] ?? path.join(repo, "target/debug/seikika"), ["serve", work, "--listen", address], {
      env: { ...environment, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_CONNECTORS: "off", SEIKIKA_STATE_DIR: path.join(work, "state") },
      stdio: ["ignore", "ignore", "inherit"],
    });
    await ready("http://" + address, server);
    browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
    await journey("http://" + address, browser, process.argv[3]);
    console.log("Passed inbox delivery, approval, muting, read state and plain-text rendering.");
  } finally {
    await browser?.close();
    if (server?.pid && server.exitCode === null && !server.signalCode) {
      const closed = new Promise(resolve => server.once("exit", resolve));
      server.kill();
      await closed;
    }
    await rm(work, { recursive: true, force: true });
  }
}

run().catch(error => { console.error(error); process.exitCode = 1; });
