/**
 * Probe the synthetic accessibility holdout's rendering assumptions with Chromium.
 * These assertions concern browser-observable facts; blind readers still judge the prose.
 */
const assert = require("node:assert/strict");
const { writeFileSync } = require("node:fs");
const { createRequire } = require("node:module");
const path = require("node:path");
const requireForUI = createRequire(path.resolve(__dirname, "../../npm/report-ui/package.json"));
const { chromium } = requireForUI("playwright");

async function run() {
  const browser = await chromium.launch({
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || process.env.CHROMIUM_BIN || undefined,
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 375, height: 780 } });
    const observed = {};
    await page.setContent('<span style="color:red">Hold</span><span style="color:green">Ready</span>');
    observed.badgeText = await page.locator("span").allTextContents();
    assert.deepEqual(observed.badgeText, ["Hold", "Ready"]);

    const goodAlt = "After a failed retry, send the incident to its owner.";
    const badAlt = "Recovery diagram.";
    await page.setContent('<img src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==">');
    observed.diagramAccessibleNames = [];
    for (const alt of [goodAlt, badAlt]) {
      await page.locator("img").evaluate((img, name) => img.alt = name, alt);
      assert.equal(await page.getByRole("img", { name: alt }).count(), 1);
      observed.diagramAccessibleNames.push(alt);
    }

    await page.setContent('<a href="#setup">Set up the portal</a><a href="#incident">Respond to an incident</a>');
    assert.equal(await page.getByRole("link", { name: "Set up the portal" }).count(), 1);
    await page.locator("a").evaluateAll(links => links.forEach(a => a.textContent = "Read more"));
    observed.duplicateLinkNames = await page.getByRole("link", { name: "Read more" }).count();
    assert.equal(observed.duplicateLinkNames, 2);

    await page.setContent('<button onclick="document.body.dataset.copied=\'yes\'">Copy</button>');
    await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    observed.keyboardCopyActivated = await page.locator("body").getAttribute("data-copied") === "yes";
    assert.equal(observed.keyboardCopyActivated, true);

    await page.setContent('<style>@media print { span {color:black !important} }</style><span style="color:orange">Failed</span> <span style="color:blue">Skipped</span>');
    await page.emulateMedia({ media: "print" });
    observed.printLabels = await page.locator("span").evaluateAll(spans =>
      spans.map(span => [span.textContent, getComputedStyle(span).color]));
    assert.equal(observed.printLabels[0][1], observed.printLabels[1][1]);
    assert.notEqual(observed.printLabels[0][0], observed.printLabels[1][0]);
    await page.emulateMedia({ media: "screen" });

    await page.setContent('<style>body{margin:0}.clip{width:100%;overflow:clip}.row{display:flex;width:800px}.row b{display:block;min-width:400px}</style><div class="clip"><div class="row"><b>Run</b><b id="decision">Hold</b></div></div>');
    observed.decisionColumn = await page.locator("#decision").evaluate(el => ({
      viewport: innerWidth, left: el.getBoundingClientRect().left,
      overflow: getComputedStyle(el.parentElement.parentElement).overflowX,
    }));
    assert.ok(observed.decisionColumn.left >= observed.decisionColumn.viewport);
    assert.equal(observed.decisionColumn.overflow, "clip");

    await page.setContent('<p role="status">Validation complete</p>');
    observed.visibleCompletion = await page.getByRole("status").innerText();
    assert.equal(observed.visibleCompletion, "Validation complete");
    return { browser: await browser.version(), source: "synthetic fixture conditions from the frozen holdout", observed };
  } finally {
    await browser.close();
  }
}

if (!process.argv[2]) throw new Error("Provide the JSON output path.");
run().then(result => writeFileSync(process.argv[2], JSON.stringify(result, null, 2) + "\n"))
  .catch(error => { console.error(error); process.exitCode = 1; });
