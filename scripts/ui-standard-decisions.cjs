// Acceptance check against the built CLI and its embedded UI. Uses the existing Playwright CI install.
// Run from a checkout with: node scripts/ui-standard-decisions.cjs [seikika-binary]
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { cp, mkdtemp, rm, writeFile } = require("node:fs/promises");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "..");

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

async function run() {
  const work = await mkdtemp(path.join(os.tmpdir(), "seikika-decision-"));
  let server;
  let browser;
  try {
    const portal = path.join(work, "portal");
    await cp(path.join(repo, "examples/reference-portal"), portal, { recursive: true });
    const binding = {
      id: "test-approval", issuer: "release-team", standard: "release-approval", revision: "v1",
      scope: "repository:ledger", scorecard: "release", rule: "approval",
      delegates: ["adopter"], stewards: ["reviewer"],
    };
    const address = "127.0.0.1:" + await availablePort();
    const url = "http://" + address;
    const executable = process.argv[2] ?? path.join(repo, "target/debug/seikika");
    server = spawn(executable, ["serve", portal, "--fixtures", "--listen", address], {
      env: { ...process.env, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_STATE_DIR: path.join(work, "state") },
      stdio: ["ignore", "ignore", "inherit"],
    });
    let startupError;
    server.on("error", error => { startupError = error; });
    let ready = false;
    for (let attempt = 0; attempt < 100 && !ready; attempt++) {
      if (startupError) throw startupError;
      if (server.exitCode !== null) throw Error("Portal exited before becoming ready");
      ready = await fetch(url + "/readyz").then(r => r.ok).catch(() => false);
      if (!ready) await delay(100);
    }
    assert(ready, "Portal readiness deadline elapsed");

    browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
    const page = await browser.newPage();
    const decisions = page.getByRole("tab", { name: "Standard decisions" });
    await page.goto(url + "/report?as=adopter");
    await page.locator("#tab-scorecards").waitFor();
    assert.equal(await decisions.count(), 0, "scorecards alone do not enable decisions");
    await writeFile(path.join(portal, "rebellion-policy.json"), JSON.stringify({ adopter: "ledger", assignments: [binding] }));
    const outsider = await fetch(url + "/v1/rebellion", { headers: { "x-seikika-user": "observer" } });
    assert.equal(outsider.status, 200);
    assert.deepEqual((await outsider.json()).assignments, []);
    await page.reload();
    await decisions.click();
    await page.getByRole("combobox", { name: "Action", exact: true }).selectOption("reject");
    await page.getByText(/The journal records your account/).waitFor();
    const reason = "Generation discards the required change on every build.";
    await page.getByRole("textbox", { name: "Reason", exact: true }).fill(reason);
    await page.getByRole("textbox", { name: /evidence reference/i }).fill("private://fixture");
    await page.getByRole("button", { name: "Record reject", exact: true }).click();
    await page.getByText(/Effective gate enforcing/).waitFor();
    await page.getByRole("button", { name: "Read decision history" }).click();
    await page.getByText(reason, { exact: true }).waitFor();

    const cases = await fetch(url + "/v1/rebellion", { headers: { "x-seikika-user": "reviewer" } }).then(r => r.json());
    assert.equal(cases.cases.length, 1);
    assert.equal(cases.cases[0].stance, "rejected");
    assert.equal(cases.cases[0].gate, "enforcing");
    assert(!JSON.stringify(cases).includes("private://fixture"));
    await page.goto(url + "/report?as=reviewer#standard-decisions");
    await page.getByText(/Your account cannot open a case/).waitFor();

    const owner = { ...binding, id: "owner", scorecard: "ownership", rule: "has-owner" };
    const other = { ...owner, id: "other", scorecard: "another-card" };
    await writeFile(path.join(portal, "rebellion-policy.json"), JSON.stringify({ adopter: "ledger", assignments: [other, owner] }));
    const challenge = page.getByRole("link", { name: "Challenge standard" });
    await page.goto(url + "/report?as=adopter#rule/ownership/has-owner");
    await challenge.click();
    const requirement = page.getByRole("combobox", { name: "Assigned requirement" });
    await requirement.waitFor();
    assert.equal(await requirement.inputValue(), "owner");
    assert.equal(await requirement.locator("option").count(), 1);
    await page.goto(url + "/report?as=reviewer#rule/ownership/has-owner");
    await decisions.waitFor();
    assert.equal(await challenge.count(), 0);
    console.log("Passed standard decision submission, history and gate separation.");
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
