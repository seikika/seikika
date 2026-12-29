// Exercises the production CLI, its hosted UI and copied HTML using the approved artboard inputs.
import assert from "node:assert/strict";
import { showSections } from "./browser-wait.mjs";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { copyFile, cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import examples from "../fixtures/branding/examples.json" with { type: "json" };
import { launchChromium } from "./chromium.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const seikika = process.env.SEIKIKA_BIN ?? join(root, "target/debug/seikika");
const fixtures = new URL("../fixtures/branding/", import.meta.url);
const temp = await mkdtemp(join(tmpdir(), "seikika-branding-"));
const manifestPath = join(temp, "seikika.json");
const reportPath = join(temp, "report.html");
const copiedPath = join(temp, "copied.html");
const manifest = {
  apiVersion: "seikika.com/v1alpha1",
  portal: { name: "branding", title: "Engineering standards", owner: "group:platform", seikika: "0.9" },
  kinds: [{ name: "Service", identityFrom: ["native"], fields: { title: { type: "string" } }, sources: { default: ["native"] } }],
};
const run = (...args) => execFileSync(seikika, args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const saveManifest = () => writeFile(manifestPath, JSON.stringify(manifest));

async function startPortal() {
  const keeper = createServer();
  keeper.listen(0, "127.0.0.1");
  await once(keeper, "listening");
  const { port } = keeper.address();
  await new Promise(resolve => keeper.close(resolve));
  const origin = `http://127.0.0.1:${port}`;
  const processHandle = spawn(seikika, ["serve", manifestPath, "--fixtures", "--listen", `127.0.0.1:${port}`], {
    env: { ...process.env, SEIKIKA_AUTH_MODE: "dev", SEIKIKA_STATE_DIR: join(temp, "state") },
    stdio: ["ignore", "ignore", "inherit"],
  });
  for (let check = 0; check < 80; check++) {
    assert.equal(processHandle.exitCode, null, "the fixture portal stayed up");
    try {
      if ((await fetch(origin + "/readyz")).ok) return { origin, processHandle };
    } catch { /* The server has not bound its port yet. */ }
    await new Promise(resolve => setTimeout(resolve, 50));
  }
  processHandle.kill();
  throw new Error("the branding fixture portal did not become ready");
}

async function openOffline(context, path) {
  let page = await context.newPage();
  const local = pathToFileURL(path).href;
  // Managed Chromium may disable file origins. Keep the same one-response, offline contract there.
  const intercepted = "http://127.0.0.1:32167/copied-report";
  const bytes = await readFile(path);
  const unexpected = [];
  const serve = target => target.route("**/*", async route => {
    const url = route.request().url();
    if (url === local) await route.continue();
    else if (url === intercepted) await route.fulfill({ contentType: "text/html; charset=utf-8", body: bytes });
    else {
      unexpected.push(url);
      await route.abort();
    }
  });
  await serve(page);
  try { await page.goto(local); }
  catch (err) {
    if (!err.message.includes("ERR_BLOCKED_BY_ADMINISTRATOR")) throw err;
    await page.close();
    page = await context.newPage();
    await serve(page);
    await page.goto(intercepted);
  }
  return { page, unexpected };
}

function rgb(hex) {
  return [1, 3, 5].map(start => Number.parseInt(hex.slice(start, start + 2), 16));
}

function contrast(a, b) {
  const luma = values => values.map(channel => channel / 255)
    .map(x => x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)
    .reduce((sum, value, i) => sum + value * [0.2126, 0.7152, 0.0722][i], 0);
  const aa = luma(a), bb = luma(b);
  return (Math.max(aa, bb) + 0.05) / (Math.min(aa, bb) + 0.05);
}

async function checkShell(page, example, scheme) {
  await page.getByRole("heading", { name: `${example.name} engineering standards`, exact: true, level: 1 }).waitFor();
  await page.locator(".seikika-report[data-brand-accent]").waitFor();
  await page.waitForFunction(() => document.querySelector(".report-logo img")?.naturalWidth > 0);
  // Colors are read once the selected row has finished fading in.
  await page.evaluate(() => Promise.all(document.getAnimations().map(item => item.finished.catch(() => {}))));
  const rendering = await page.evaluate(() => {
    const root = document.querySelector(".seikika-report");
    const bar = getComputedStyle(root.querySelector(".sk-shell-bar"));
    const selected = root.querySelector('.sk-rail-item[aria-selected="true"]');
    const image = root.querySelector(".report-logo img");
    const color = value => value.match(/\d+/g).map(Number);
    const rootStyle = getComputedStyle(root);
    return {
      bar: color(bar.backgroundColor), rule: color(bar.borderBlockEndColor),
      marker: color(getComputedStyle(selected, "::before").backgroundColor),
      page: color(rootStyle.backgroundColor), selected: color(getComputedStyle(selected).backgroundColor),
      semantic: ["success", "danger", "warning", "accent", "focus"].map(role => rootStyle.getPropertyValue(`--color-${role}`).trim()),
      image: [image.naturalWidth, image.naturalHeight, getComputedStyle(image).objectFit],
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    };
  });
  assert.deepEqual(rendering.image, [example.width, example.height, "contain"]);
  if (example.file === examples.github.file) {
    const visibleRows = await page.locator(".report-logo img").evaluate(image => {
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d");
      const scale = Math.min(canvas.width / image.naturalWidth, canvas.height / image.naturalHeight);
      context.drawImage(image, 0, 0, image.naturalWidth * scale, image.naturalHeight * scale);
      const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
      let rows = 0;
      for (let y = 0; y < canvas.height; y++) {
        const start = y * canvas.width * 4;
        const row = data.subarray(start, start + canvas.width * 4);
        if (row.some((channel, index) => index % 4 === 3 && channel > 127)) rows++;
      }
      return rows;
    });
    assert(visibleRows >= 12, "the GitHub wordmark has visible lettering at header size");
  }
  assert.equal(rendering.overflow, 0);
  assert(contrast(rendering.rule, rendering.bar) >= 3, "header rule contrast");
  assert(contrast(rendering.marker, rendering.selected) >= 3, "current-view contrast on the selected row");
  assert(contrast(rendering.marker, rendering.page) >= 3, "current-view contrast on the page");
  if (contrast(rgb(example.color), rendering.bar) >= 3) assert.deepEqual(rendering.rule, rgb(example.color));
  const dark = ["#74c896", "#f08a80", "#d8c27a", "#93bfe8", "#93bfe8"];
  const light = ["#1f6a3c", "#b0302a", "#77601b", "#2a5885", "#2a5885"];
  assert.deepEqual(rendering.semantic, scheme === "dark" ? dark : light);
}

async function checkNarrowNavigation(page) {
  const nav = page.getByRole("navigation", { name: "Report sections" });
  const picker = nav.getByRole("button", { name: /Overview.*All sections/ });
  await picker.waitFor();
  assert.equal(await picker.getAttribute("aria-expanded"), "false");
  await showSections(page);
  await nav.getByRole("tab", { name: /^Scorecards/ }).waitFor();
  await nav.getByRole("tab", { name: "Assessments", exact: true }).waitFor();
  const tabs = await nav.getByRole("tab").evaluateAll(items => items.map(tab => {
    const box = tab.getBoundingClientRect();
    return [tab.textContent.trim(), box.left, box.right, box.height];
  }));
  assert(tabs.every(([, left, right, height]) => left >= 0 && right <= 320 && height >= 40),
    `all tabs fit and have usable targets at 320px: ${JSON.stringify(tabs)}`);
  const overview = nav.getByRole("tab", { name: "Overview", selected: true });
  await overview.press("ArrowDown");
  await overview.press("ArrowRight");
  const catalog = nav.getByRole("tab", { name: /^Catalog/, selected: true });
  await catalog.waitFor();
  await catalog.press("End");
  const assessments = nav.getByRole("tab", { name: "Assessments", selected: true });
  await assessments.waitFor();
  assert(await assessments.evaluate(tab => document.activeElement === tab), "keyboard navigation moves focus to the active view");
  await assessments.press("Home");
  await overview.waitFor();
  await overview.press("Escape");
  await picker.waitFor();
  assert.equal(await picker.getAttribute("aria-expanded"), "false");
  assert(await picker.evaluate(el => el === document.activeElement));
}

let browser;
try {
  browser = await launchChromium();
  const padded = { ...examples.github, file: "github-padded.png", width: 160, height: 160 };
  for (const example of [...Object.values(examples), padded]) {
    manifest.portal.title = `${example.name} engineering standards`;
    manifest.portal.branding = { color: example.color, logo: example.file };
    const file = join(temp, example.file);
    await copyFile(new URL(example.file, fixtures), file);
    await saveManifest();
    run("validate", manifestPath);
    run("report", manifestPath, "--fixtures", "-o", "web", "--out", temp);
    run("report", manifestPath, "--fixtures", "-o", "html", "--out", reportPath);
    await copyFile(reportPath, copiedPath);
    const expected = JSON.parse(await readFile(join(temp, "report.json"), "utf8")).branding;
    assert.match(expected.logo, /^data:image\/(png|webp);base64,/);
    assert.equal(expected.color, example.color);

    const { origin, processHandle } = await startPortal();
    try {
      const response = await fetch(origin + "/v1/views/report?partial=true", { headers: { "X-Seikika-User": "review" } });
      assert.equal(response.status, 200);
      assert.deepEqual((await response.json()).branding, expected);
      for (const [scheme, viewport] of [["light", { width: 1280, height: 800 }], ["dark", { width: 390, height: 844 }]]) {
        const portal = await browser.newPage({ colorScheme: scheme, viewport });
        const errors = [];
        portal.on("pageerror", err => errors.push(err.message));
        portal.on("console", msg => { if (msg.type() === "error") errors.push(msg.text()); });
        await portal.goto(origin + "/?as=review");
        await checkShell(portal, example, scheme);
        assert.deepEqual(errors, [], "branding renders under the hosted content security policy");
        await portal.close();
      }
    } finally {
      const exited = once(processHandle, "exit");
      processHandle.kill();
      await exited;
    }

    // Opening the copied HTML cannot depend on the portal process or the source logo file.
    await rm(file);
    for (const scheme of ["light", "dark"]) {
      const context = await browser.newContext({ offline: true, colorScheme: scheme });
      const { page, unexpected } = await openOffline(context, copiedPath);
      await checkShell(page, example, scheme);
      if (example.name === "Spotify" && scheme === "dark") {
        await page.emulateMedia({ media: "print" });
        const printColors = await page.locator(".report-title, .report-main h2, .report-main p").evaluateAll(nodes =>
          nodes.filter(node => node.getBoundingClientRect().height > 0).map(node => getComputedStyle(node).color));
        assert(printColors.length >= 3, "the printed report includes the title, content heading, and body text");
        assert(printColors.every(color => contrast(color.match(/\d+/g).map(Number), [255, 255, 255]) >= 4.5),
          "the title and report content are readable in print without backgrounds");
        const pdf = await page.pdf({ printBackground: false, pageRanges: "1" });
        assert(pdf.includes("/Subtype /Image"), "the printed report contains logo artwork");
      }
      assert.deepEqual(unexpected, []);
      await context.close();
    }
  }

  const starter = join(temp, "repo-portal-starter");
  await cp(join(root, "examples/repo-portal-starter"), starter, { recursive: true });
  const starterManifest = join(starter, "seikika.yaml");
  const starterText = await readFile(starterManifest, "utf8");
  await copyFile(new URL(examples.github.file, fixtures), join(starter, examples.github.file));
  await writeFile(starterManifest, starterText.replace("  title: Repository standards", [
    "  title: GitHub engineering standards", "  branding:", "    logo: github.png", '    color: "#000000"',
  ].join("\n")));
  run("report", starter, "--fixtures", "-o", "html", "--out", reportPath);
  const narrowContext = await browser.newContext({ offline: true, viewport: { width: 320, height: 760 }, colorScheme: "dark" });
  try {
    const { page } = await openOffline(narrowContext, reportPath);
    await checkShell(page, examples.github, "dark");
    await checkNarrowNavigation(page);
    const inventory = page.getByRole("heading", { name: "Inventory", exact: true });
    await inventory.waitFor();
    const repository = page.locator(".kcard").filter({ has: page.getByRole("link", { name: "Repository", exact: true }) });
    const doc = page.locator(".kcard").filter({ has: page.getByRole("link", { name: "Doc", exact: true }) });
    const repositoryLevels = repository.locator(".kmix");
    const docLevels = doc.locator(".kmix");
    const screenRepository = await repositoryLevels.innerText();
    const screenDoc = await docLevels.innerText();
    assert.match(screenRepository, /1 none.*1 bronze.*2 silver/);
    assert.match(screenDoc, /1 none.*1 bronze/);
    await page.emulateMedia({ media: "print" });
    await page.getByRole("navigation", { name: "Report sections" }).waitFor({ state: "hidden" });
    await page.getByRole("searchbox", { name: "Search kinds or entities" }).waitFor({ state: "hidden" });
    await page.getByRole("button", { name: "Grid" }).waitFor({ state: "hidden" });
    await repositoryLevels.waitFor({ state: "hidden" });
    await page.locator(".briefing .paper").first().waitFor();
    await page.emulateMedia({ media: "screen" });
    await page.getByLabel("Include inventory in print").check();
    await page.emulateMedia({ media: "print" });
    await repositoryLevels.waitFor();
    await docLevels.waitFor();
    assert.equal(await repositoryLevels.innerText(), screenRepository, "print retains the Repository level counts");
    assert.equal(await docLevels.innerText(), screenDoc, "print retains the Doc level counts");
    assert.equal(await repository.locator(".bar").evaluate(bar => getComputedStyle(bar).printColorAdjust), "exact");
  } finally {
    await narrowContext.close();
  }

  const finalHtml = await readFile(copiedPath, "utf8");
  const finalLogo = JSON.parse(await readFile(join(temp, "report.json"), "utf8")).branding.logo;
  const brokenImage = finalHtml.replace(finalLogo, "data:image/png;base64,AAAA");
  await writeFile(copiedPath, brokenImage.replace('"color":"#000000"', '"color":"#FFFFFF"'));
  const context = await browser.newContext({ offline: true });
  const fallback = await openOffline(context, copiedPath);
  await fallback.page.locator(".report-brand .sk-brand-mark").waitFor();
  await fallback.page.locator(".seikika-report[data-brand-accent]").waitFor();
  const fallbackMarker = await fallback.page.getByRole("tab", { selected: true }).evaluate(tab => {
    const channels = value => value.match(/\d+/g).map(Number);
    return [channels(getComputedStyle(tab, "::before").backgroundColor), channels(getComputedStyle(tab).backgroundColor)];
  });
  assert(contrast(...fallbackMarker) >= 3, "white is adjusted for the light current-view marker");
  assert.deepEqual(fallback.unexpected, []);
  await fallback.page.close();

  delete manifest.portal.branding;
  await saveManifest();
  run("report", manifestPath, "--fixtures", "-o", "html", "--out", copiedPath);
  const legacy = await openOffline(context, copiedPath);
  await legacy.page.locator(".report-brand .sk-brand-mark").waitFor();
  assert.equal(await legacy.page.locator(".seikika-report[data-branded]").count(), 0);
  assert.deepEqual(legacy.unexpected, []);
  await context.close();

  manifest.portal.branding = { color: "#123" };
  await saveManifest();
  assert.throws(() => run("validate", manifestPath), err => /\/portal\/branding\/color/.test(err.stdout + err.stderr));
  manifest.portal.branding = { logo: "../logo.png" };
  await saveManifest();
  assert.throws(() => run("validate", manifestPath), err => /choose a logo file inside the portal directory/.test(err.stdout + err.stderr));
  const png = await readFile(new URL(examples.stripe.file, fixtures));
  for (const [file, bytes] of [
    ["empty.png", Buffer.concat([png.subarray(0, 33), png.subarray(-12)])],
    ["empty.webp", Buffer.from("524946461600000057454250565038580a00000000000000000000000000", "hex")],
  ]) {
    await writeFile(join(temp, file), bytes);
    manifest.portal.branding = { logo: file };
    await saveManifest();
    assert.throws(() => run("validate", manifestPath), err => /file that contains image data/.test(err.stdout + err.stderr));
  }
  console.log("Stripe, Spotify and GitHub branding passed on real hosted portals and copied reports.");
} finally {
  await browser?.close();
  await rm(temp, { recursive: true, force: true });
}
