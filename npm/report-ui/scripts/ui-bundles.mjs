// Own pages and components with the program as it ships (docs/design/ui-bundles.md): serve
// examples/portal-pages and read it in a browser.
//   node npm/report-ui/scripts/ui-bundles.mjs   (SEIKIKA_BIN_DIR picks a build; SCREENSHOTS a folder)
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import axe from "axe-core";
import { launchChromium } from "./chromium.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const bin = process.env.SEIKIKA_BIN_DIR ?? join(root, "target/debug");
const work = await mkdtemp(join(tmpdir(), "seikika-ui-bundles-"));
let server, browser;

/** Serve a portal on a free port, and give its address. */
async function serve(portal) {
  server = spawn(join(bin, "seikika"), ["serve", portal, "--fixtures", "--listen", "127.0.0.1:0"], {
    env: { ...process.env, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_CONNECTORS_DIR: bin, SEIKIKA_STATE_DIR: join(work, "state") },
  });
  const said = [];
  const address = Promise.withResolvers();
  for (const stream of [server.stdout, server.stderr]) {
    createInterface({ input: stream }).on("line", line => {
      said.push(line);
      const found = /on (http:\/\/127\.0\.0\.1:\d+)/.exec(line);
      if (found) address.resolve(found[1]);
    });
  }
  server.once("exit", () => address.reject(new Error("The portal stopped:\n" + said.join("\n"))));
  return address.promise;
}

try {
  await cp(join(root, "examples/portal-pages"), join(work, "portal"), { recursive: true });
  const manifest = join(work, "portal/seikika.yaml");
  const text = await readFile(manifest, "utf8");
  await writeFile(manifest, text.replaceAll("../../packages", join(root, "packages")));
  const url = await serve(join(work, "portal"));
  const who = "ann";
  const reader = { "x-seikika-user": who };

  let report;
  for (let i = 0; !report?.ui && i < 100; i++) {
    const answer = await fetch(url + "/v1/views/report", { headers: reader });
    report = answer.ok ? await answer.json() : undefined;
    if (!report?.ui) await new Promise(resolve => setTimeout(resolve, 100));
  }
  assert.deepEqual(report.ui.pages.map(p => p.name).sort(), ["costs", "links", "teams"]);

  browser = await launchChromium();
  const context = await browser.newContext({ serviceWorkers: "block", reducedMotion: "reduce" });
  const page = await context.newPage();
  const problems = [];
  page.on("pageerror", error => problems.push(error.message));
  page.on("console", message => { if (["error", "warning"].includes(message.type())) problems.push(message.text()); });
  const menu = page.getByRole("tab", { name: "Cloud costs" });
  const shot = async name => { if (process.env.SCREENSHOTS) await page.screenshot({ path: join(process.env.SCREENSHOTS, name + ".png"), fullPage: true }); };

  const asked = [];
  page.on("request", request => { if (request.url().includes("/ui/bundles/")) asked.push(request.url()); });
  const opened = await page.goto(url + "/?as=" + who);
  assert.match(opened.headers()["content-security-policy"], /form-action 'self'; base-uri 'self'/, "a page cannot post to another site");
  await menu.waitFor();
  assert.deepEqual(asked, [], "own code loads on the first page that may use it");
  await menu.click();
  await page.getByRole("heading", { name: "By team" }).waitFor();
  assert.equal(await page.title(), "Cloud costs · Acme");
  await page.evaluate(axe.source);
  const found = await page.evaluate(() => globalThis.axe.run("main", { runOnly: ["wcag2a", "wcag2aa"] }));
  assert.deepEqual(found.violations.flatMap(v => v.nodes.map(n => n.failureSummary + n.html)), []);
  await shot("costs");

  await page.getByLabel("Team").selectOption({ label: "Payments" });
  await page.getByRole("heading", { name: "By team" }).waitFor({ state: "detached" });
  assert.match(page.url(), /#page\/costs\?team=/);
  await page.reload();
  await page.getByRole("heading", { name: "By component" }).waitFor();
  assert.equal(await page.getByLabel("Team").inputValue(), "group:default/payments", "a reload keeps the choice");
  await menu.click();
  await page.getByRole("heading", { name: "By team" }).waitFor();

  await page.goto(url + "/?as=" + who + "#entity/component%3Adefault%2Fcheckout");
  await page.getByRole("heading", { name: "What does it cost to run?" }).waitFor();
  await page.getByRole("group", { name: "Cost of each month" }).waitFor();
  await page.getByText("Ask group:default/payments before you change its size.").waitFor();
  await shot("component");

  await page.goto(url + "/?as=" + who + "#page/teams");
  await page.getByText("4 teams own 6 components.").waitFor();
  await shot("teams");
  await page.goto(url + "/?as=" + who + "#page/links");
  await page.getByRole("heading", { name: "Operate" }).waitFor();
  assert.equal(await page.getByRole("link", { name: "Status page" }).getAttribute("href"), "https://status.acme.example");
  await shot("links");
  await page.setViewportSize({ width: 390, height: 844 });
  for (const name of ["links", "costs"]) {
    await page.goto(url + "/?as=" + who + "#page/" + name);
    await page.getByRole("heading", { level: 3 }).first().waitFor();
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), name + " fits a phone");
  }
  assert.deepEqual(problems, []);

  // An author saves the file and reloads. A mistake in one module leaves the others working.
  const module = join(work, "portal/ui/acme.js");
  const source = await readFile(module, "utf8");
  await writeFile(module, source.replace("teams own", "groups own"));
  await page.goto(url + "/?as=" + who + "#page/teams");
  await page.reload();
  await page.getByText("4 groups own 6 components.").waitFor();
  // A framework draws a block a moment after mount returns. One that fails takes its heading along.
  const block = body => writeFile(module, source.replace('if (!params.owner) return false;', body + "\n      if (!params.owner) return false;"));
  await block('setTimeout(() => element.append("Drawn later"), 50); if (params.owner) return;');
  await page.goto(url + "/?as=" + who + "#entity/component%3Adefault%2Fcheckout");
  await page.reload();
  await page.getByText("Drawn later").waitFor();
  await writeFile(module, source + "\n}");
  await page.goto(url + "/?as=" + who + "#page/teams");
  await page.reload();
  await page.getByRole("alert").getByText("No loaded module has the component acme/teams").waitFor();
  assert.ok(problems.some(p => p.includes("Cannot load the UI bundle /ui/bundles/acme/")), problems.join("\n"));
  await page.goto(url + "/?as=" + who + "#page/costs");
  await page.getByRole("heading", { name: "By team" }).waitFor();
  console.log("Own pages and components: all checks passed");
} finally {
  await browser?.close();
  server?.kill();
  await rm(work, { recursive: true, force: true });
}
