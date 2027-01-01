// Browser tests for the docs site's simulators: the connector workbench, guided tour and fault
// lab, the federation playground and evolution simulator, and the CLI reference filter. They run
// against the built site (npm/site/dist) in Chromium, as a reader would use them, and compare what
// the browser computes with what the build computed natively: the conformance kit's verdicts, the
// tour's claims, the fault lab's pinned replay hashes and each scenario's tests. Each page must also
// load without script errors, work from the keyboard, fit a phone's width, and its islands must pass
// axe-core's serious and critical WCAG A and AA rules. See docs/design/frontend.md, "Interactive docs pages".
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { checkActionPlayground } from "./action-playground.mjs";
import { launchChromium } from "./chromium.mjs";
import { waitForCount } from "./browser-wait.mjs";

const only = process.argv.slice(2);
if (process.env.GITHUB_ACTIONS === "true" && process.env.GITHUB_WORKFLOW === "pages") {
  assert.equal(only.length, 0, "Pages requires the full simulator suite");
}

const require = createRequire(import.meta.url);
const root = fileURLToPath(new URL("../../../", import.meta.url));
const docs = resolve(root, "npm/site/dist");
const generated = join(root, "npm/site/.generated");
const sandbox = JSON.parse(readFileSync(join(generated, "connector-sandbox.json"), "utf8"));
const federation = JSON.parse(readFileSync(join(generated, "federation.json"), "utf8"));
const axeSource = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
// The table crates/seikika-connect-core/src/sim.rs pins: seed 1 of each profile, natively.
const pinned = Object.fromEntries([...readFileSync(join(root, "crates/seikika-connect-core/src/sim.rs"), "utf8")
  .matchAll(/\("(\w+)", "([0-9a-f]{16})"\)/g)].map(m => [m[1], m[2]]));
assert(pinned.bad && pinned.calm, "sim.rs pins the fault lab's replay hashes");

const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json",
  ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".wasm": "application/wasm" };
const site = createServer(async (request, response) => {
  const pathname = new URL(request.url, "http://localhost").pathname;
  const file = resolve(docs, "." + decodeURIComponent(pathname), ...(pathname.endsWith("/") ? ["index.html"] : []));
  if (!file.startsWith(docs + sep)) return response.writeHead(404).end();
  try {
    const contents = await readFile(file);
    response.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream" }).end(contents);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ok, fail) => site.once("error", fail).listen(0, "127.0.0.1", ok));
const origin = `http://127.0.0.1:${site.address().port}/`;
const browser = await launchChromium();
const failures = [];
const completed = new Set();

function selected(name) {
  return !only.length || only.some(filter => name.includes(filter));
}

async function check(name, path, body) {
  if (!selected(name)) return;
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  const started = Date.now();
  try {
    await page.goto(origin + path);
    await body(page);
    await accessible(page);
    await fits(page, path);
    assert.deepEqual(errors, [], "no script errors");
    completed.add(name);
    console.log(`ok ${name} (${Date.now() - started} ms)`);
  } catch (e) {
    failures.push(name);
    console.error(`not ok ${name}: ${e.message}`);
  } finally {
    await page.close();
  }
}

/** Serious and critical axe-core violations of WCAG 2.0–2.2 A and AA inside the page's islands, in their current
 * state, in the light theme and then the dark one. */
async function accessible(page) {
  await page.addScriptTag({ content: axeSource });
  for (const theme of ["light", "dark"]) {
    await page.evaluate(t => { document.documentElement.dataset.theme = t; }, theme);
    assert.deepEqual(await violations(page), [], `axe-core finds no serious or critical violation (${theme})`);
  }
}

async function violations(page) {
  return page.evaluate(async () => {
    const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
    // The islands only: Starlight's own markup is checked with the rest of the site.
    const r = await window.axe.run({ include: [document.querySelector(".clause-lab") ? ".clause-lab" : document.querySelector(".decision") ? ".decision" : "astro-island"] }, { resultTypes: ["violations"], runOnly: { type: "tag", values: tags } });
    return r.violations.filter(v => v.impact === "serious" || v.impact === "critical")
      .map(v => `${v.id}: ${v.nodes.slice(0, 3).map(n => n.target.join(" ")).join(", ")}`);
  });
}

/** At a phone's width, the page scrolls vertically only; wide tables and code scroll inside themselves. */
async function fits(page, path) {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(origin + path);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  assert(overflow <= 1, `the page is ${overflow}px wider than a 390px screen`);
}

const tabCount = (page, label) => page.getByRole("tab", { name: new RegExp(`^${label} \\(`) });
const countIn = async (locator) => (await locator.textContent()).match(/\((\d+)(?:\/(\d+))?\)/).slice(1).map(Number);

await check("OpenClauseSpec compares archived measurements", "start/openclausespec/", async page => {
  await page.goto(origin);
  await page.getByRole("link", { name: /Try one standard in Python and Rust/ }).click();
  await page.waitForURL(origin + "start/openclausespec/");
  const lab = page.locator(".clause-lab");
  const cases = JSON.parse(readFileSync(join(generated, "portable.json"), "utf8"));
  const expected = [["pass", "pass"], ["pass", "fail"], ["unknown", "pass"], ["fail", "pass"]];
  assert.equal(cases.length, expected.length);
  for (const width of [1280, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await lab.getByRole("radio").first().check();
    await lab.getByRole("radio").first().focus();
    for (const [i, trial] of cases.entries()) {
      if (i) await page.keyboard.press("ArrowRight");
      const panel = lab.locator(`[data-replay="${trial.id}"]:visible`);
      await panel.waitFor();
      assert.equal(await panel.getAttribute("data-replay"), trial.id);
      assert.deepEqual(await panel.locator(".outcome").allTextContents(), expected[i]);
      assert.deepEqual(trial.rows.map(row => row.status), expected[i]);
      assert.equal(await panel.locator(".must").textContent(), trial.clause.must);
      const receipt = panel.locator("article details").first();
      await receipt.locator("summary").press("Enter");
      assert.ok((await receipt.innerText()).includes(trial.rows[0].receipt_sha256));
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
      await receipt.locator("summary").press("Enter");
      await lab.getByRole("radio").nth(i).focus();
    }
  }
});

await check("OpenClauseSpec restores the exact decision and recovers from denied copy", "start/openclausespec/", async page => {
  const cases = JSON.parse(readFileSync(join(generated, "portable.json"), "utf8"));
  const trial = cases.find(c => c.id === "threshold-12");
  const rust = trial.rows.find(r => r.name === "itoa");
  const lab = page.locator(".clause-lab");
  const button = lab.getByRole("button", {name:"Copy decision for itoa"});
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({width:390, height:844});
  await lab.getByRole("radio", {name:"Twelve passes"}).check();
  assert.match(page.url(), /#trial-threshold-12$/);
  await page.reload();
  const result = lab.locator('[data-replay="threshold-12"]:visible');
  await result.waitFor();
  assert.match(await result.innerText(), /1 more pass needed/);
  assert.match(await result.innerText(), /Rust falls one pass short/);
  assert.match(await result.innerText(), /Pass minimum met\s+2,682/);
  assert.equal(await result.locator('summary[aria-label="Inspect measurement for itoa"]').count(), 1);
  await page.evaluate(() => Object.defineProperty(navigator,"clipboard",{configurable:true,
    value:{writeText:async text=>sessionStorage.setItem("decision",text)}}));
  await button.press("Enter");
  await lab.getByText("Decision copied", {exact:true}).waitFor();
  const copied = await page.evaluate(()=>sessionStorage.getItem("decision"));
  for (const value of [trial.clause.id, trial.clause.sha256, rust.receipt_sha256, rust.expected_sha256, "fail"]) {
    assert.ok(copied.includes(value));
  }
  assert.ok(!copied.includes(cases[0].clause.sha256));
  assert.match(copied, /passed 11/);
  assert.match(copied, /failed 0/);
  assert.ok(!copied.includes("127.0.0.1"));
  await lab.getByRole("radio", {name:"Missing count"}).check();
  await lab.getByRole("button",{name:"Return to Twelve passes"}).press("Enter");
  await lab.locator('input[value="threshold-12"]:focus').waitFor({state:"attached"});
  assert.equal(await page.evaluate(()=>document.activeElement.value), "threshold-12");
  assert.equal(await lab.getByText("Decision copied").count(), 0);
  await page.goBack();
  assert.equal(await lab.locator("[data-replay]:visible").getAttribute("data-replay"),"selection-xml");
  await page.goForward();
  await page.evaluate(() => Object.defineProperty(navigator,"clipboard",{value:{
    writeText:async()=>{throw new Error("denied");}
  }}));
  await button.press("Enter");
  const manual = lab.getByRole("textbox", {name:"itoa decision text"});
  await manual.waitFor();
  assert.equal(await manual.inputValue(), copied);
  assert.ok(await manual.evaluate(el=>el.selectionEnd - el.selectionStart === el.value.length));
  assert.equal(await lab.getByText("Decision copied").count(), 0);
});

await check("OpenClauseSpec keeps missing evidence distinct from a failure", "standards/verification.html", async page => {
  await page.goto(origin + "start/openclausespec/");
  await page.locator('main a[href="/standards/handbook.html#design-panel"]').click();
  await page.locator("article#design-panel:visible h1").waitFor();
  await page.goto(origin + "standards/verification.html");
  await page.getByRole("link", { name: /Inspect decisions/ }).click();
  const cards = page.locator(".kind-card");
  await cards.first().waitFor();
  assert.equal(await cards.count(), 4);
  assert.match(await page.locator(".verification-summary").innerText(), /1 of 3 in scope passed/);
  const pending = cards.filter({ hasText: "pending" });
  assert.match(await pending.innerText(), /Unknown · Missing evidence/);
  const shortfall = await cards.filter({ hasText: "itoa" }).innerText();
  assert.match(shortfall, /11 passed · 0 failed/);
  assert.match(shortfall, /expected >= 12, observed 11/);
  assert.match(shortfall, /Check test discovery and selection/);
  assert.doesNotMatch(shortfall, /repair failures/);
  assert.doesNotMatch(await cards.filter({ hasText: "guide" }).innerText(), /repair failures/);
  await page.getByRole("button", { name: "Grid", exact: true }).click();
  await page.getByRole("table").getByText("unknown", { exact: true }).first().waitFor();
  await page.getByRole("button", { name: "Cards", exact: true }).click();
  await pending.getByRole("link").press("Enter");
  await page.setViewportSize({ width: 390, height: 844 });
  const details = page.locator(".decision details");
  await details.locator("summary").press("Enter");
  assert.match(await details.innerText(), /seikika-verify assess/);
  assert.doesNotMatch(await details.innerText(), /Measurement receipt/);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
});

await check("workbench runs a card and resyncs", "connector-sandbox/", async page => {
  const cards = page.getByRole("group", { name: "Test cards" }).getByRole("button");
  assert.equal(await cards.count(), sandbox.cards.length);
  assert.equal(await cards.first().getAttribute("aria-pressed"), "true");
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await page.getByText(/registered as /).waitFor();
  await page.getByRole("button", { name: `Resync ${sandbox.cards[0].records.join(", ")}` }).click();
  await page.waitForFunction(() => /Catalog \([1-9]/.test(document.querySelector("[role=tab]:nth-child(2)")?.textContent ?? ""));
  await page.getByRole("tab", { name: /^Commands/ }).click();
  await page.getByRole("cell", { name: "succeeded" }).first().waitFor({ timeout: 20_000 });
  await page.getByRole("tab", { name: /^Catalog/ }).click();
  const [records] = await countIn(tabCount(page, "Catalog"));
  await waitForCount(page.locator("table tbody tr"), records);
  await page.getByRole("button", { name: "Stop" }).click();
  await page.getByText("Press Run to start the connector.").waitFor();
});

// A failing card's conformance run in the browser must give the verdicts the build computed.
for (const key of ["steady", "liar"]) {
  await check(`workbench conformance matches the build for ${key}`, `connector-sandbox/?card=${key}`, async page => {
    const card = sandbox.cards.find(c => c.key === key);
    const kit = sandbox.kit[key];
    const pressed = page.getByRole("group", { name: "Test cards" }).getByRole("button", { pressed: true });
    await pressed.filter({ hasText: card.title }).waitFor();
    await page.getByRole("button", { name: "Run conformance" }).click();
    const passed = kit.filter(c => c.passed).length;
    await page.getByRole("tab", { name: `Conformance (${passed}/${kit.length})` }).waitFor({ timeout: 60_000 });
    const verdicts = await page.locator("table tbody tr").evaluateAll(rows => rows.map(r =>
      [r.cells[1].textContent.trim(), r.cells[0].textContent.includes("pass")]));
    assert.deepEqual(verdicts, kit.map(c => [c.name, c.passed]));
  });
}

await check("workbench is operable from the keyboard", "connector-sandbox/", async page => {
  const liar = sandbox.cards.find(c => c.key === "liar");
  await page.getByRole("group", { name: "Test cards" }).getByRole("button").first().focus();
  for (let i = sandbox.cards.indexOf(liar); i > 0; i--) await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await page.waitForURL(/\?card=liar$/);
  await page.getByRole("button", { name: new RegExp(`^${liar.title}`), pressed: true }).waitFor();
  // The source is a CodeMirror editor once it loads: a textbox that shows the card's code, unedited.
  const source = page.getByRole("textbox", { name: "Connector source" });
  await page.locator(".cm-editor").waitFor();
  assert((await source.textContent()).includes(liar.code.split("\n")[0]), "the editor shows the card's code");
  const reset = page.getByRole("button", { name: "Reset code" });
  await waitForCount(reset, 0);
  // Tab indents and stays in the editor; Escape, then Tab, moves on to Run (WCAG 2.1.2).
  await source.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Tab");
  assert(await source.evaluate(e => e.contains(document.activeElement)), "Tab stays in the editor");
  await reset.waitFor(); // the Tab indented the last line, so the code is edited
  await page.keyboard.press("Escape");
  await page.keyboard.press("Tab");
  assert(await page.getByRole("button", { name: "Run", exact: true }).evaluate(b => b === document.activeElement), "Escape, then Tab, leaves");
  // A syntax error is marked in the text before anything runs.
  await source.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("\nconst = 1;");
  await page.locator(".cm-lint-marker-error").first().waitFor();
  await reset.click();
  await waitForCount(reset, 0);
  await waitForCount(page.locator(".cm-lint-marker-error"), 0);
  // The session views are tabs: arrows move between them, and only the selected one is a Tab stop.
  await page.getByRole("tab", { name: "Timeline" }).focus();
  await page.keyboard.press("ArrowLeft");
  await page.getByRole("tab", { name: /^Conformance/, selected: true }).waitFor();
  assert(await page.getByRole("tab", { name: /^Conformance/ }).evaluate(t => t === document.activeElement));
  await page.getByRole("tabpanel").getByText("Press Run conformance.", { exact: false }).waitFor();
  await page.keyboard.press("Home");
  await page.getByRole("tab", { name: "Timeline", selected: true }).waitFor();
});

await check("tour replays its chapters in the browser", "connector-sandbox/tour/", async page => {
  const chapters = page.locator("ol.cx-steps > li");
  assert.equal(await chapters.count(), sandbox.tour.length);
  // As built, every claim held.
  assert.equal(await page.getByLabel("What this chapter claims").getByText("✗").count(), 0);
  for (const key of ["round-trip", "quarantine", "at-scale"]) {
    const chapter = page.locator(`li#${key}`);
    await chapter.getByRole("button", { name: "Play it here" }).click();
    await chapter.getByText("Checked in your browser just now.").waitFor({ timeout: 90_000 });
    const claims = chapter.getByLabel("What this chapter claims");
    assert.equal(await claims.getByText("✗").count(), 0, `${key}: every claim holds in the browser`);
    assert(await claims.getByText("✓").count() > 0, `${key}: it makes a claim`);
    await chapter.getByRole("button", { name: "Play it again" }).waitFor();
  }
});

await check("fault lab replays the pinned hashes", "connector-sandbox/fault-lab/", async page => {
  const hash = page.locator("p", { hasText: "Replay hash" }).locator("code");
  const profiles = page.getByRole("group", { name: "Fault profiles" });
  const preset = sandbox.profiles.find(p => p.key === "bad");
  await profiles.getByRole("button", { name: preset.title, pressed: true }).waitFor();
  await page.waitForFunction(want => document.querySelector(".fed-muted code")?.textContent === want, pinned.bad);
  await profiles.getByRole("button", { name: "Calm" }).click();
  await page.waitForFunction(want => document.querySelector(".fed-muted code")?.textContent === want, pinned.calm);
  await page.getByRole("button", { name: "Next seed" }).click();
  await page.waitForFunction(was => { const h = document.querySelector(".fed-muted code")?.textContent; return h && h !== was; }, pinned.calm);
  assert.notEqual(await hash.textContent(), pinned.calm);
  const chart = page.getByRole("img", { name: /^Catalog freshness over virtual time/ });
  assert.equal(await chart.locator("path.series").count(), 2, "both arms are drawn");
  const invariants = page.locator("table", { has: page.getByRole("columnheader", { name: "Invariant" }) }).locator("tbody tr");
  assert(await invariants.count() > 0);
  assert.equal(await invariants.locator("td:nth-child(2) [data-s=fail]").count(), 0, "every invariant holds for Seikika");
  await chart.hover();
  await page.locator(".cx-tip").waitFor();
});

await check("fault lab opens a linked profile", "connector-sandbox/fault-lab/?profile=hostile", async page => {
  await page.getByRole("group", { name: "Fault profiles" }).getByRole("button", { name: "Hostile upstream", pressed: true }).waitFor();
  await page.waitForFunction(want => document.querySelector(".fed-muted code")?.textContent === want, pinned.hostile);
});

await check("playground evaluates each scenario", "federation/playground/", async page => {
  const banner = page.getByRole("status").filter({ hasText: "Evaluated in" });
  await banner.waitFor();
  const select = page.getByRole("combobox", { name: "Load a scenario" });
  const reset = page.getByRole("button", { name: "Reset" });
  assert(federation.scenarios.length > 0);
  for (const s of federation.scenarios) {
    await select.selectOption(s.name);
    await page.waitForFunction(name => document.querySelector(".fed-banner")?.dataset.scenario === name, s.name);
    const n = s.result.assertions.length;
    await page.getByRole("tab", { name: `Tests (${n}/${n})` }).waitFor();
    // Reset is disabled while the editor holds the scenario as published.
    assert(await reset.isDisabled());
  }
  const editor = page.getByRole("textbox", { name: /^Scenario YAML/ });
  await page.locator(".cm-editor").waitFor();
  await editor.fill("portals: [}");
  await page.locator(".fed-banner[data-s=error]").waitFor();
  // The engine's parse error is marked where it is, with its message.
  await page.locator(".cm-lint-marker-error").hover();
  await page.locator(".cm-tooltip-lint").getByText(/at line 1 column \d+/).waitFor();
  await reset.click();
  await page.waitForFunction(name => document.querySelector(".fed-banner")?.dataset.scenario === name, await select.inputValue());
  await banner.waitFor();
  assert(await reset.isDisabled());
  await waitForCount(page.locator(".cm-lint-marker-error"), 0);
});

await check("scenario page hydrates its views", "federation/acquisition/", async page => {
  const s = federation.scenarios.find(x => x.name === "acquisition");
  const n = s.result.assertions.length;
  const views = page.getByRole("tablist", { name: "Scenario views" });
  await views.scrollIntoViewIfNeeded();
  // The server renders the tabs before Vue can handle the first click.
  await page.locator("astro-island:not([ssr])").filter({ has: views }).waitFor();
  const tests = views.getByRole("tab", { name: `Tests (${n}/${n})` });
  await tests.click();
  await page.getByRole("tabpanel").getByText(s.result.assertions[0].name, { exact: false }).first().waitFor();
  await page.keyboard.press("ArrowRight");
  await views.getByRole("tab", { name: "Organization", selected: true }).waitFor();
});

await check("evolution simulator steps through a change", "federation/evolution/", async page => {
  const step = page.getByRole("slider", { name: "Step" });
  await page.locator("astro-island:not([ssr])").filter({ has: step }).waitFor();
  const waitForStep = index => page.waitForFunction(
    value => document.querySelector('input[aria-label="Step"]')?.value === value, String(index),
  );
  const protocol = page.getByRole("region", { name: "As a protocol" });
  const invariants = protocol.locator("li[data-ok]");
  const expected = await invariants.count();
  const last = Number(await step.getAttribute("max"));
  assert(expected > 0 && last > 0);
  for (let i = 0; i <= last; i++) {
    if (i) await page.getByRole("button", { name: "Forward" }).click();
    await waitForStep(i);
    assert.equal(await invariants.count(), expected);
    assert.equal(await protocol.locator('li[data-ok="true"]').count(), expected, `all invariants hold at step ${i}`);
  }
  await page.getByRole("button", { name: "First", exact: true }).click();
  await waitForStep(0);
  await page.getByRole("button", { name: "Last" }).click();
  await waitForStep(last);
  await page.getByRole("tab", { name: "Reorganize" }).focus();
  await page.keyboard.press("ArrowRight");
  await page.getByRole("tab", { name: "Change a standard", selected: true }).waitFor();
  await waitForStep(0);
  const examples = page.getByRole("radiogroup", { name: "Example" }).getByRole("radio");
  await examples.first().focus();
  await page.keyboard.press("ArrowRight");
  assert.equal(await examples.nth(1).getAttribute("aria-checked"), "true");
});

await check("standards playground compiles both formats and scores one fixture", "operators/compiled-skills/playground/", async page => {
  const source = page.getByRole("textbox", { name: "seikika.yaml" });
  const compile = page.getByRole("button", { name: "Compile outputs" });
  const output = page.getByRole("region", { name: "Published output" });
  const awaitText = (text) => output.getByText(text, { exact: true }).waitFor();
  const edit = (label, value) => page.getByRole("textbox", { name: label }).fill(value);
  const wasmResponse = page.waitForResponse(response => response.url().endsWith("/standards/seikika-standards.wasm"));

  await awaitText("fail");
  const manifest = await source.inputValue();
  await source.fill(manifest.replace("entity.lines <= 2", "entity.lines <= 3"));
  await compile.click();
  assert.equal((await wasmResponse).status(), 200, "the browser fetched the actual WASM asset");
  await awaitText("pass");
  await awaitText("entity.lines <= 3");

  const human = output.getByRole("radio", { name: "Human docs" });
  await human.focus();
  await page.keyboard.press("ArrowRight");
  const skill = output.locator('pre[aria-label="Agent skill"]');
  assert.match(await skill.textContent(), /Automated checks[\s\S]*entity\.lines <= 3/);
  await page.keyboard.press("ArrowRight");
  const review = output.locator('pre[aria-label="Review rules"]');
  assert.match(await review.textContent(), /Enforced by tools[\s\S]*entity\.lines <= 3/);
  assert.match(await review.textContent(), /## Review criteria[\s\S]*subtracts tax from price/);

  await page.getByRole("radio", { name: "README.md" }).focus();
  await page.keyboard.press("Space");
  const guide = await page.getByRole("textbox", { name: "README.md" }).inputValue();
  await edit("README.md", guide.replace("Verify the receipt calculation", "Verify the total"));
  await compile.click();
  await page.getByText(/missing guide heading/).waitFor();
  assert.match(await review.textContent(), /entity\.lines <= 3/, "an invalid draft keeps the last successful output");

  await page.getByRole("radio", { name: "recipe.json" }).focus();
  await page.keyboard.press("Space");
  const recipe = await page.getByRole("textbox", { name: "recipe.json" }).inputValue();
  await edit("recipe.json", recipe.replace("Verify the receipt calculation", "Verify the total"));
  await compile.click();
  await page.waitForFunction(() => document.querySelector('pre[aria-label="Review rules"]')?.textContent.includes("## Verify the total"));

  await human.focus();
  await page.keyboard.press("Space");
  await output.getByText("Selected author guidance", { exact: true }).click();
  assert.match(await output.getByLabel("Selected guide excerpt").textContent(), /Verify the total/);
  await page.getByRole("button", { name: "Reset example" }).click();
  await awaitText("fail");
  await awaitText("entity.lines <= 2");
});

await check("standards playground loads its compiler in Next", "next/operators/compiled-skills/playground/", async page => {
  const wasm = page.waitForResponse(response => response.url().endsWith("/next/standards/seikika-standards.wasm"));
  await page.getByRole("button", { name: "Compile outputs" }).click();
  assert.equal((await wasm).status(), 200);
  const source = page.getByRole("region", { name: "Standard source" });
  await source.getByText("All three outputs updated.", { exact: true }).waitFor();
});

await check("inventory query count matches SQLite", "next/data/", async page => {
  const lab = page.getByRole("region", { name: "Inventory query simulator" });
  await page.locator("astro-island:not([ssr]) .pipeline").waitFor();
  const status = lab.getByRole("status");
  const decisions = lab.getByRole("table", { name: "Inventory decisions by report" });
  const counts = async (query, reuse, rejected) => {
    for (const [name, expected] of [["SQL query", query], ["Reuse", reuse], ["Rejected", rejected]]) {
      assert.equal(await decisions.getByRole("cell", { name, exact: true }).count(), expected, name);
    }
  };
  const reports = lab.getByLabel("Reports");
  const policy = lab.getByLabel("Policy");
  const state = lab.getByLabel("Initial cache");
  await counts(1, 2, 0);
  assert.ok(await reports.isEnabled(), "the model is interactive after hydration");
  await reports.focus();
  assert.match(await status.innerText(), /1 query, then reuse · 3 scored reports/);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  // The Pages build has already compared this example to real SQLite traces.
  const lesson = await readFile(join(docs, "next/data/learn/index.html"), "utf8");
  const [, live, reused, saved] = lesson.match(/live=(\d+), prefer-existing=(\d+), saved=(\d+)/);
  assert.equal(await status.innerText(), reused + " query, then reuse · " + live + " scored reports · " + saved + " fewer queries than live");
  await page.keyboard.press("Tab");
  assert.ok(await policy.evaluate(el => el === document.activeElement));
  await policy.selectOption("require-existing");
  assert.match(await status.innerText(), /Stopped · 0 queries · 0 scores/);
  await counts(0, 0, 5);
  await state.selectOption("valid");
  await counts(0, 5, 0);
  assert.match(await status.innerText(), /0 queries, all reused · 5 scored reports/);
  await state.selectOption("expired");
  await counts(0, 0, 5);
  await policy.selectOption("prefer-existing");
  await counts(0, 0, 5);
  assert.match(await status.innerText(), /Stopped .*expired/);
  await state.selectOption("valid");
  await counts(0, 5, 0);
  await policy.selectOption("live");
  for (const value of ["empty", "valid", "expired"]) {
    await state.selectOption(value);
    await counts(5, 0, 0);
  }
  assert.match(await status.innerText(), /5 queries · 5 scored reports .*ignores the cache/);
  const staticPage = await browser.newPage({ javaScriptEnabled: false, viewport: { width: 320, height: 844 } });
  try {
    await staticPage.goto(origin + "next/data/");
    const example = staticPage.getByRole("region", { name: "Inventory query simulator" });
    assert.equal(await example.locator("select:disabled").count(), 3);
    assert.equal(await example.getByRole("cell", { name: "Reuse", exact: true }).count(), 2);
    assert.ok(await example.evaluate(e => e.scrollWidth <= e.clientWidth), "static example fits");
  } finally {
    await staticPage.close();
  }
});

await check("core explorer lights what each capability uses", "maintainers/architecture/", async page => {
  const data = JSON.parse(readFileSync(join(generated, "architecture.json"), "utf8"));
  const lab = page.getByRole("region", { name: "Core explorer" });
  await page.locator("astro-island:not([ssr]) .explainer").waitFor();
  assert.equal(await lab.locator("li[data-lit], .sk-layer > ul:not(.does) > li").count(), data.parts.length + data.programs.length + data.packages.length);
  for (const c of data.capabilities) {
    await lab.getByRole("radio", { name: c.label, exact: true }).check();
    assert.equal(await lab.getByRole("status").innerText(), c.summary);
    await waitForCount(lab.locator('li[data-lit="true"]'), c.uses.length + c.programs.length + c.packages.length);
  }
  await page.keyboard.press("ArrowUp");
  assert.equal(await lab.getByRole("status").innerText(), data.capabilities.at(-2).summary, "arrow keys pick");
  await lab.getByRole("radio", { name: "Nothing", exact: true }).check();
  await waitForCount(lab.locator("li[data-lit]"), 0);
});

await check("operator walkthrough and move step from the keyboard", "next/operators/how-it-works/", async page => {
  const load = file => JSON.parse(readFileSync(join(root, "npm/site/src/data", file), "utf8"));
  await waitForCount(page.locator("astro-island:not([ssr]) .explainer"), 3);
  const walk = page.getByRole("region", { name: "Portal walkthrough" });
  for (const journey of load("portal-flow.json").journeys) {
    await walk.getByRole("radio", { name: journey.label }).check();
    for (const [i, step] of journey.steps.entries()) {
      assert.equal(await walk.getByRole("status").innerText(), `Step ${i + 1} of ${journey.steps.length}: ${step.title}`);
      assert.equal(await walk.locator(".says").innerText(), step.text);
      if (i < journey.steps.length - 1) await walk.getByRole("button", { name: "Next", exact: true }).press("Enter");
    }
  }
  const move = page.getByRole("region", { name: "Stages of the move" });
  const { stages } = load("backstage-move.json");
  await move.getByRole("button", { name: /Today/ }).press("End");
  assert.equal(await move.getByRole("status").innerText(), `Step ${stages.length} of ${stages.length}: ${stages.at(-1).title}`);
  assert.ok(await move.getByRole("button", { name: new RegExp(stages.at(-1).title) }).evaluate(e => e === document.activeElement));
  assert.ok(await move.getByRole("button", { name: "Next", exact: true }).isDisabled());
  assert.ok((await move.innerText()).includes(stages.at(-1).back));
});

await check("carry-over checklist answers as the guide does", "next/operators/how-it-works/", async page => {
  const { rows } = JSON.parse(readFileSync(join(generated, "backstage-move.json"), "utf8"));
  const text = parts => parts.map(p => p.text).join("");
  await waitForCount(page.locator("astro-island:not([ssr]) .explainer"), 3);
  const lab = page.getByRole("region", { name: "Carry-over checklist" });
  assert.equal(await lab.getByRole("checkbox").count(), rows.length);
  for (const row of rows) await lab.getByRole("checkbox", { name: text(row.what), exact: true }).check();
  for (const row of rows) {
    const shown = lab.locator(`[data-verdict="${row.verdict}"] li`).filter({ has: page.getByText(text(row.what), { exact: true }) });
    assert.equal((await shown.locator(":scope > span").innerText()).trim(), text(row.detail).trim());
  }
  for (const href of await lab.locator("li a").evaluateAll(links => links.map(a => a.getAttribute("href")))) {
    assert.match(href, /^(https:|\/next\/)/, "links stay in this edition");
  }
  for (const row of rows) await lab.getByRole("checkbox", { name: text(row.what), exact: true }).uncheck();
  assert.match(await lab.getByRole("status").innerText(), /^0 picked/);
});

await check("CLI reference filters commands", "start/cli/", async page => {
  const search = page.getByRole("searchbox");
  const count = page.locator(".cli-ref__count");
  const links = page.locator(".cli-ref__list a:visible code");
  const original = await links.allTextContents();
  assert.ok(original.length > 1);
  async function expectCommands(names, filtered) {
    await waitForCount(links, names.length);
    assert.deepEqual(await links.allTextContents(), names);
    assert.equal(await count.getAttribute("aria-live"), "polite");
    const prefix = filtered ? `${names.length} of ` : "";
    assert.equal((await count.innerText()).trim(), `${prefix}${original.length} commands`);
  }
  await expectCommands(original, false);
  await search.fill("connector test");
  await expectCommands(["seikika connector test"], true);
  await search.fill("no-such-command-92751");
  await expectCommands([], true);
  await search.fill("");
  await expectCommands(original, false);
});

if (selected("action playground")) {
  for (const path of ["users/actions/", "next/users/actions/"]) {
    await checkActionPlayground(browser, origin + path);
  }
  completed.add("action playground");
}
await browser.close();
site.close();
if (failures.length) {
  console.error(`${failures.length} simulator check(s) failed: ${failures.join("; ")}`);
  process.exit(1);
}
assert(completed.size > 0, `No simulator checks ran for ${JSON.stringify(only)}`);
for (const filter of only) {
  assert([...completed].some(name => name.includes(filter)), `No simulator check matched ${filter}`);
}

// A full run must still exercise the five docs contracts in .seikika/testing/contracts.yaml
// if a check is accidentally removed. Additional examples cannot substitute for these journeys.
if (!only.length) {
  for (const name of [
    "workbench runs a card and resyncs",
    "tour replays its chapters in the browser",
    "fault lab replays the pinned hashes",
    "playground evaluates each scenario",
    "evolution simulator steps through a change",
    "standards playground compiles both formats and scores one fixture",
    "inventory query count matches SQLite",
    "CLI reference filters commands",
    "action playground",
  ]) assert(completed.has(name), `Missing required simulator check: ${name}`);
}
