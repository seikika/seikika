// Exercise the two dated, operator-built portfolio examples without network access.
// Pass the two web output directories. CAPTURE optionally retains task screenshots.
import assert from "node:assert/strict";
import { join } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { launchChromium } from "./chromium.mjs";

const [cncf, apache] = process.argv.slice(2);
assert.ok(cncf && apache, "Pass the CNCF and Apache web report directories");
const capture = process.env.CAPTURE;
if (capture) mkdirSync(capture, { recursive: true });
const snapshot = JSON.parse(readFileSync(join(cncf,"report.json")));
const go = snapshot.children.flatMap(c => Object.values(c.report.entities)
  .filter(e => e.fields.language === "go"));
const found = go.filter(e => e.fields.testEntry === "pass").length;
assert.ok(found && found < go.length);
const browser = await launchChromium();
try {
  for (const width of [390,1366,320]) {
    const errors = [];
    const page = await browser.newPage({ viewport: { width, height: 844 },
      colorScheme: width === 320 ? "dark" : "light", reducedMotion:"reduce" });
    page.setDefaultTimeout(8000);
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.origin !== "https://example.test" || !["/","/apache/"].includes(url.pathname)) return route.abort();
      return route.fulfill({ path:join(url.pathname === "/" ? cncf : apache,"index.html"), contentType:"text/html" });
    });
    const link = name => page.getByRole("link",{name}).first();
    const check = async name => {
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),0,name);
      if (capture) await page.screenshot({path:join(capture,name+"-"+width+".png"),fullPage:true});
    };
    const home = async () => {
      await link(/^Overview$/).click();
      await page.locator(".fd-highlights").waitFor();
    };
    const find = async value => {
      await home();
      await page.locator(".fd-search input").fill(value);
    };
    await page.goto("https://example.test/");
    await page.locator(".fd-highlights").waitFor();
    await check("overview");
    await find("no-such-record-ever");
    await page.getByRole("button",{name:"Clear search"}).press("Enter");
    assert.ok(await page.locator(".fd-search input").evaluate(el => el === document.activeElement));
    await find("OpenFGA");
    await check("find-project");
    await link(/OpenFGA · Census project/).click();
    await page.getByText("Expose checks across members",{exact:true}).first().waitFor();
    assert.match(await page.locator("main").innerText(), /Failed/);
    await link(/Primary.*openfga\/openfga/).click();
    await link(/Project language.*OpenFGA/).click();
    await link(/Expose a test command/).click();
    await link(/Compare .* results/).click();
    const bucket = link(/^go\s/i);
    assert.ok((await bucket.innerText()).includes(found+" / "+go.length));
    await bucket.click();
    await link(/^Not evaluated /).click();
    await page.locator(".fd-result").first().waitFor();
    assert.equal(await page.locator(".fd-between [role=status]").innerText(),
      (go.length-found)+" of "+go.length+" go results · Not evaluated");
    await check("skipped-go");
    const address = page.url();
    await page.locator(".fd-result a").first().click();
    await page.getByText("Published evidence",{exact:true}).waitFor();
    await page.goBack();
    await page.locator(".fd-result").first().waitFor();
    assert.equal(page.url(),address);
    await page.reload();
    await page.locator(".fd-result").first().waitFor();
    assert.match(await page.locator(".fd-result").first().innerText(),/Not evaluated/);
    await link(/^Next/).click();
    await page.getByText(/^Page 2 of/).first().waitFor();
    assert.equal(await page.getByText(/^Page 2 of/).count(), 2);
    await home();
    await link(/Most failures/).click();
    await page.locator(".fd-result summary").first().click();
    assert.match(await page.locator(".fd-result").first().innerText(),/Visible checks.*fail/);
    await check("failed-repo");
    await page.locator(".fd-result .fd-links a").first().click();
    await page.getByText(/Artifact SHA-256/).waitFor();
    await link(/Inspect only/).click();
    await link(/Return to whole federation/).click();
    await find("youki");
    await link(/youki · Rust/).click();
    await page.getByText(/Separate checks/).waitFor();
    assert.match(await page.locator("main").innerText(),/test-basic/);
    await page.getByRole("button",{name:"Share",exact:true}).click();
    await page.getByRole("button",{name:"Show link"}).click();
    assert.equal(await page.getByLabel("View link",{exact:true}).inputValue(),page.url());
    await check("shared-review");
    await page.goto("https://example.test/apache/");
    await find("arrow");
    await link(/Arrow.*Go.*Project language/i).click();
    await link(/Compare .* results/).click();
    await page.locator(".fd-result").first().waitFor();
    assert.equal(await page.locator(".fd-tools select").inputValue(),"language");
    await check("arrow-peers");
    assert.deepEqual(errors,[]);
    console.log("Portfolio tasks passed at",width);
    await page.close();
  }
} finally {
  await browser.close();
}
