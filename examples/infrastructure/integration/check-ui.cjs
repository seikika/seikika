// Check the actual offline portal artifacts at the two viewport sizes used in review.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");
const { createRequire } = require("node:module");
const ui = createRequire(path.resolve(__dirname, "../../../npm/report-ui/package.json"));
const { chromium } = ui("playwright");

async function main() {
  const output = path.resolve(process.argv[2]);
  const server = http.createServer((request, response) => {
    const portal = { "/studio": "studio", "/regional": "regional" }[request.url];
    if (!portal) return response.writeHead(404).end();
    response.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
    fs.createReadStream(path.join(output, portal, "public/index.html")).pipe(response);
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
  const issues = [];
  try {
    for (const width of [390, 1280]) {
      const page = await browser.newPage({ viewport: { width, height: 844 }, reducedMotion: "reduce" });
      page.on("pageerror", error => issues.push(error.message));
      for (const [org, id] of [["studio", "studio-logs"], ["regional", "regional-ledger"]]) {
        await page.goto(`http://127.0.0.1:${server.address().port}/${org}`);
        const body = page.locator("#report-body");
        await body.getByRole("heading", {name:"Needs attention"}).waitFor();
        if (org === "studio") assert.match(await body.innerText(), /1 entity is at none/);
        await page.evaluate(id => { location.hash = "entity/" + encodeURIComponent("stack:" + id); }, id);
        await body.getByText(/Recorded GitLab decision/).first().waitFor();
        const content = await body.innerText();
        assert.match(content, /merge refused/i);
        assert.match(content, org === "studio" ? /original bytes unavailable/ : /previous-team.*finance/);
        assert.ok(await body.getByRole("link", { name: "GitLab merge request" }).count());
        if (org === "regional") assert.ok(content.indexOf("Held by Observed configuration") < content.indexOf("Durable infrastructure recovery is verified"));
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
        await page.addScriptTag({ path: ui.resolve("axe-core/axe.min.js") });
        const violations = await page.evaluate(async () => (await axe.run(document)).violations);
        for (const item of violations.filter(x => ["critical","serious"].includes(x.impact))) {
          issues.push(`${org} at ${width}px: ${item.id}`);
        }
      }
      await page.close();
    }
  } finally {
    await browser.close();
    await new Promise(resolve => server.close(resolve));
  }
  assert.deepEqual(issues, []);
  console.log("Two rendered organization portals passed the desktop and mobile reader checks.");
}
main().catch(error => { console.error(error); process.exitCode = 1; });
