// Documentation in a real browser, as three readers of examples/backstage-docs: pages, API
// operations and search work, what a reader may not see leaves no trace, and a hostile page
// and hostile diagrams neither run nor load anything. Then a file changes under an open page.
// Usage: node scripts/ui-docs.cjs <seikika url> <the served checkouts>
const assert = require("node:assert/strict");
const { readFile, writeFile } = require("node:fs/promises");
const { join } = require("node:path");
const { chromium } = require("playwright");

const [base, checkouts] = process.argv.slice(2);
const docs = (entity, page) => `#docs?${new URLSearchParams({ entity, ...(page && { page }) })}`;

async function reader(browser, user, options = {}) {
  const context = await browser.newContext({ viewport: { width: 1200, height: 900 }, deviceScaleFactor: 2, reducedMotion: "reduce", ...options });
  const page = await context.newPage();
  const problems = [];
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("dialog", (dialog) => { problems.push(`dialog: ${dialog.message()}`); void dialog.dismiss(); });
  page.on("console", (message) => /content security policy/i.test(message.text()) && problems.push(message.text()));
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(base) && !url.startsWith("data:")) problems.push(`request: ${url}`);
  });
  const open = async (hash) => {
    await page.goto("about:blank");
    await page.goto(`${base}/?as=${user}${hash}`);
  };
  const shot = (name) => process.env.SCREENSHOTS && page.screenshot({ path: `${process.env.SCREENSHOTS}/${name}.png` });
  return { page, open, shot, problems };
}

async function owner(browser) {
  const { page, open, shot, problems } = await reader(browser, "alice");
  await open("#docs");
  await page.getByRole("link", { name: "Payments service", exact: true }).click();
  const article = page.locator("article.doc-page");
  await page.getByRole("heading", { name: "Home", level: 2 }).waitFor();
  const image = article.getByRole("img", { name: /Checkout calls payments/ });
  await image.waitFor();
  assert.ok(await image.evaluate((img) => img.decode().then(() => img.naturalWidth > 0)), "the image must show");
  await shot("page");
  await article.getByRole("link", { name: "issue a refund", exact: true }).click();
  const heading = article.getByRole("heading", { name: "Partial refunds" });
  await heading.waitFor();
  await page.waitForFunction(() => document.activeElement?.id === "doc-partial-refunds");
  await page.getByRole("navigation", { name: "Pages", exact: true }).getByRole("link", { name: "Rotate the signing key" }).click();
  await article.getByText("Add the new key beside the old one.").waitFor();

  await page.getByRole("combobox", { name: "Search", exact: true }).fill("refund part");
  await page.getByRole("combobox", { name: "Search", exact: true }).press("Enter");
  const results = page.getByRole("list", { name: "Documentation results" });
  await results.getByRole("link", { name: "POST /payments/{id}/refunds" }).waitFor();
  await shot("search");
  await results.getByRole("link", { name: "POST /payments/{id}/refunds" }).click();
  await article.getByText("Idempotency-Key").waitFor();
  await shot("operation");
  await article.getByRole("link", { name: "All operations" }).click();
  await article.getByRole("link", { name: "GET /payments/{id}" }).waitFor();

  await open("#entity/component%3Apayments");
  await page.getByRole("link", { name: "Issue a refund" }).waitFor();

  // Alice is not on the ledger's team.
  await open("#docs");
  await page.getByRole("link", { name: "Payments service" }).waitFor();
  assert.equal(await page.getByText(/ledger/i).count(), 0);
  await open(docs("component:ledger", "index.md"));
  await page.getByText("Nothing in the catalog you can see has this address.").waitFor();
  assert.equal(await page.getByText("heliotrope").count(), 0);
  await open("#search?q=heliotrope");
  await page.getByText("No documentation or API operations match").waitFor();
  assert.deepEqual(problems, []);
}

async function member(browser) {
  const { page, open, problems } = await reader(browser, "bob");
  await open("#search?q=heliotrope");
  await page.getByRole("list", { name: "Documentation results" }).getByRole("link", { name: "Ledger" }).click();
  await page.locator("article.doc-page").getByText("heliotrope").waitFor();
  assert.deepEqual(problems, []);
}

async function hostile(browser) {
  const { page, open, shot, problems } = await reader(browser, "alice", { viewport: { width: 390, height: 844 } });
  await open(docs("component:payments", "hostile.md"));
  const article = page.locator("article.doc-page");
  await article.getByText("The end of the hostile page.").waitFor();
  await article.getByText("Bold words").hover();
  for (const name of ["script link", "entity link", "data link", "hidden page", "server file", "portal api", "anchor"]) {
    assert.equal(await article.getByRole("link", { name }).count(), 0, `${name} must not be a link`);
  }
  const found = await article.evaluate((root) => {
    // The portal adds one Copy button beside each code block. Any other button came from the page.
    const own = new Set([...root.querySelectorAll(".doc-code > pre + .doc-code-copy:last-child > button:last-child")]);
    const all = [...root.querySelectorAll("*")].filter((e) => !own.has(e));
    return {
      elements: all.map((e) => e.localName).filter((n) => ["script", "style", "iframe", "svg", "form", "button", "img", "object", "embed"].includes(n)),
      handlers: all.flatMap((e) => e.getAttributeNames()).filter((n) => n.startsWith("on") || n === "style"),
      addresses: [...root.querySelectorAll("[href]")].map((e) => e.getAttribute("href")).filter((h) => !h.startsWith("#docs?")),
      wide: document.documentElement.scrollWidth > document.documentElement.clientWidth,
      pwned: window.pwned,
    };
  });
  // The one address left is the tracker's, as a link the reader can choose to open.
  assert.deepEqual(found, { elements: [], handlers: [], addresses: ["https://evil.example/pixel.png"], wide: false, pwned: undefined });
  await shot("hostile");
  assert.deepEqual(problems, []);
}

async function diagrams(browser) {
  const { page, open, shot, problems } = await reader(browser, "alice");
  await open(docs("component:payments", "diagrams.md"));
  const article = page.locator("article.doc-page");
  const drawn = article.getByRole("img", { name: /^Diagram/ });
  await article.getByText(/could not be drawn/).waitFor();
  await drawn.nth(1).waitFor();
  assert.equal(await drawn.count(), 2);
  // An image runs nothing and loads nothing, whatever the drawing holds.
  assert.ok(await drawn.first().evaluate((img) => img.src.startsWith("data:image/svg+xml,") && img.decode().then(() => img.naturalWidth > 0)));
  await drawn.nth(1).click();
  const frames = page.frames().filter((frame) => frame !== page.mainFrame());
  assert.deepEqual(await Promise.all(frames.map((frame) => frame.evaluate(() => window.origin))), ["null"]);
  assert.equal(await page.evaluate(() => window.pwned), undefined);
  await shot("diagrams");
  // The frame's policy may refuse what a drawing asks for. A request or a script would be a hole.
  assert.deepEqual(problems.filter((problem) => !/content security policy/i.test(problem)), []);
}

/** A page that stays open learns of a changed file, says so, and shows it without a reload of the tab. */
async function changedFile(browser) {
  const { page, open, problems } = await reader(browser, "alice");
  await open("#entity/component%3Apayments");
  const before = page.getByText("Takes card payments and refunds them.").first();
  const after = page.getByText("Takes card payments and pays out twice a day.").first();
  await before.waitFor();
  await page.evaluate(() => { window.sameTab = true; });
  const file = join(checkouts, "payments/catalog-info.yaml");
  const text = await readFile(file, "utf8");
  assert.ok(text.includes("Takes card payments and refunds them."));
  await writeFile(file, text.replace("Takes card payments and refunds them.", "Takes card payments and pays out twice a day."));
  // The page asks every ten seconds. It offers the change, so that nothing moves under a reader.
  await page.getByRole("button", { name: "Newer data — update" }).click({ timeout: 60_000 });
  await after.waitFor();
  assert.equal(await before.count(), 0, "the old text must be gone");
  assert.equal(await page.evaluate(() => window.sameTab), true, "the tab must not reload");
  assert.deepEqual(problems, []);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
  try {
    await Promise.all([owner(browser), member(browser), hostile(browser), diagrams(browser)]);
    // On its own, because every open page is told of the change.
    await changedFile(browser);
  } finally {
    await browser.close();
  }
  console.log("  pages, operations, search, permissions, the hostile page and the hostile diagrams hold, and an open page takes in a changed file");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
