// Exercise the two dated, operator-built portfolio examples without network access.
// Pass the two web output directories. CAPTURE optionally retains task screenshots.
import assert from "node:assert/strict";
import { join } from "node:path";
import { createRequire } from "node:module";
import { readFileSync, mkdirSync } from "node:fs";
import { launchChromium } from "./chromium.mjs";

const [cncf, apache] = process.argv.slice(2);
assert.ok(cncf && apache, "Pass the CNCF and Apache web report directories");
const axeSource = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"),"utf8");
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
    const context = await browser.newContext({ viewport: { width, height: 844 },
      colorScheme: width === 320 ? "dark" : "light", reducedMotion:"reduce" });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    context.on("weberror", event => errors.push(event.error().message));
    await context.route("**/*", route => {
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
    await link(/Compare two publications/).press("Enter");
    const searchSource = page.getByRole("textbox",{name:"Search sources or revisions"});
    await searchSource.fill("openfga/openfga");
    await link(/^Compare · openfga\/openfga ·/i).press("Enter");
    await page.getByRole("heading",{name:"Choose a second publication"}).waitFor();
    await searchSource.fill("kubernetes/kubernetes");
    await link(/^Compare with this publication · kubernetes\/kubernetes ·/i).press("Enter");
    await page.getByRole("heading",{name:"Compare publications"}).waitFor();
    const pairUrl = page.url();
    const pair = page.locator(".pair");
    assert.match(await pair.innerText(),/8 shared checks · 3 with different result counts · 1 reported on one side only/);
    const testEntry = link(/Identify a Go test entry point/);
    assert.match(await testEntry.innerText(),/openfga\/openfga[\s\S]*1 passed[\s\S]*kubernetes\/kubernetes[\s\S]*1 not evaluated/);
    assert.match(await link(/Offer a Go race test/).innerText(),/No result published/);
    await check("compare-publications");
    await testEntry.click();
    const evidence = page.locator(".pair .evidence");
    await evidence.waitFor();
    const deepLink = page.url();
    await page.reload();
    await evidence.waitFor();
    assert.equal(page.url(),deepLink);
    assert.match(await evidence.innerText(),/Reported input[\s\S]*Go tests · pass[\s\S]*skipped this check/);
    await check("paired-evidence");
    await link(/Back to comparison/).click();
    await testEntry.waitFor();
    assert.equal(page.url(),pairUrl);
    await home();
    await link(/^Guide$/).click();
    await link(/^go test\s+\d/).click();
    const lookup = page.getByRole("search", {name:"Find a matching record"}).locator("input");
    await lookup.fill("OpenFGA");
    await lookup.press("Enter");
    await page.locator(".example").filter({hasText:"OpenFGA"}).waitFor();
    assert.match(await page.locator(".example").innerText(), /Runs package tests/);
    await check("guide");
    await home();
    // Compiled styles can arrive in a different order in standalone HTML.
    await page.addScriptTag({ content: axeSource });
    const contrast = await page.evaluate(async () => {
      const result = await window.axe.run(".fd-highlights", {runOnly:["color-contrast"]});
      return result.violations.flatMap(v => v.nodes.map(n => n.failureSummary));
    });
    assert.deepEqual(contrast, []);
    if (width <= 390) {
      const units = page.getByText("What counts as a record?",{exact:true});
      await units.press("Enter");
      assert.match(await page.locator(".fd-definitions").innerText(),/primary repository/);
      await units.press("Enter");
    }
    await link(new RegExp("^go · " + go.length + " .*Expose a test command","i")).click();
    await page.getByRole("heading",{name:/^Expose a test command/}).waitFor();
    assert.ok((await page.locator(".fd-selection").innerText()).includes(go.length+" of "+go.length));
    const summary = await page.locator(".fd-context").innerText();
    assert.ok(summary.includes(found+" / "+go.length+" passed"));
    const skipped = page.locator('.fd-context a[data-bucket="skipped"]');
    assert.equal(await skipped.locator("b").innerText(),String(go.length-found));
    assert.match(await skipped.innerText(), /Not evaluated/);
    await home();
    await page.getByText("Advanced tools",{exact:true}).click();
    await page.getByRole("button",{name:"Explore federation"}).click();
    await page.locator(".grid-agg").first().waitFor();
    assert.ok(await page.locator(".grid-agg").evaluateAll(elements =>
      elements.every(e => e.getBoundingClientRect().height >= 24 && e.getBoundingClientRect().width >= 24)));
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({state:"hidden"});
    await find("no-such-record-ever");
    await page.getByRole("button",{name:"Clear search"}).press("Enter");
    assert.ok(await page.locator(".fd-search input").evaluate(el => el === document.activeElement));
    await find("OpenFGA");
    await check("find-project");
    await link(/OpenFGA · Census project/).click();
    await page.getByText("Expose checks across members",{exact:true}).first().waitFor();
    assert.match(await page.locator("main").innerText(), /Failed/);
    await page.getByRole("button",{name:/See related records with failed checks · 4 of 13/}).press("Enter");
    assert.match(await page.evaluate(() => document.activeElement.innerText),/Related records/);
    await link(/Primary.*openfga\/openfga/).click();
    await link(/Project language.*OpenFGA/).click();
    await link(/Expose a test command/).click();
    await link(/Compare .* project language results/).click();
    const bucket = link(/^go\s/i);
    assert.ok((await bucket.innerText()).includes(found+" / "+go.length));
    await bucket.click();
    await link(/^Not evaluated /).click();
    const skippedStatus = (go.length-found)+" of "+go.length+" go results · Not evaluated";
    await page.locator(".fd-between [role=status]").filter({hasText:skippedStatus}).waitFor();
    assert.equal(await page.locator(".fd-between [role=status]").innerText(),skippedStatus);
    const lengths = await page.locator(".fd-panel .fd-bar").evaluateAll(bars => bars.map(bar => bar.clientWidth));
    assert.ok(lengths.length > 1 && new Set(lengths).size === 1, "group bars must use the same scale");
    await check("skipped-go");
    await page.locator(".fd-result summary").first().click();
    assert.match(await page.locator(".fd-result").first().innerText(),/counts under Not evaluated/);
    await check("skipped-evidence");
    const address = page.url();
    await page.locator(".fd-result a").first().click();
    await page.getByText("Published evidence",{exact:true}).waitFor();
    await page.goBack();
    await page.locator(".fd-result").first().waitFor();
    assert.equal(page.url(),address);
    await check("restored-go");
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
    const sourceLink = page.locator(".fd-result .fd-links a").first();
    const source = new URLSearchParams((await sourceLink.getAttribute("href")).split("?")[1]).get("source");
    const digest = snapshot.children.find(child => "child:"+JSON.stringify([child.key]) === source)?.digest;
    assert.match(digest, /^[a-f0-9]{64}$/);
    await sourceLink.click();
    const publication = page.locator('.report-sources [data-publication][aria-current="true"]');
    assert.equal(await publication.getAttribute("data-publication"),source);
    await publication.getByText("Report fingerprint", {exact:true}).press("Enter");
    await publication.getByText("Artifact SHA-256 " + digest, {exact:true}).waitFor();
    await publication.getByRole("link",{name:/Explore this scope/}).click();
    await page.locator(".fd-scope").waitFor();
    assert.equal(new URLSearchParams(page.url().split("?")[1]).get("scope"),source);
    await link(/Return to whole federation/).click();
    await find("youki");
    await link(/youki · Rust/).click();
    const refs = link(/Record references · Support/);
    await refs.press("Enter");
    await page.waitForURL(/evidence=references/);
    assert.equal(await page.evaluate(() => document.activeElement.innerText),"Record references");
    const reviewVisible = tab => tab.locator('.fd-facts a[href$="justfile#L45-L53"]').first().evaluate(e => {
      const rect = e.getBoundingClientRect();
      return rect.top >= 0 && rect.bottom <= innerHeight;
    });
    assert.ok(await reviewVisible(page),"the jump should reveal the cited review on the first screen");
    await check("review-evidence");
    await link(/^Separate checks · 1/).press("Enter");
    await page.waitForURL(/evidence=separate/);
    assert.match(await page.evaluate(() => document.activeElement.innerText),/Separate checks in this publication/);
    assert.match(await page.locator("main").innerText(),/test-basic/);
    await link(/^Inspect this record/).press("Enter");
    await page.waitForURL(/evidence=references/);
    await page.getByRole("button",{name:"Share",exact:true}).click();
    if (width === 320) await page.evaluate(() =>
      Object.defineProperty(navigator,"clipboard",{value:undefined, configurable:true}));
    await page.getByRole("button",{name:"Copy link"}).click();
    await page.getByText(/Link copied|Copy the selected address/).waitFor();
    assert.equal(await page.getByLabel("View link",{exact:true}).inputValue(),page.url());
    if (width === 320) {
      await page.getByText(/Copy the selected address/).waitFor();
      assert.ok(await page.getByLabel("View link",{exact:true}).evaluate(e =>
        document.activeElement === e && e.selectionEnd - e.selectionStart === e.value.length));
    }
    await check("shared-review");
    const recipient = await page.context().newPage();
    await recipient.goto(page.url());
    await recipient.getByText(/Separate checks in this publication/).waitFor({timeout:8000});
    assert.match(await recipient.locator("main").innerText(),/test-basic/);
    await recipient.locator('[data-record-section="references"]:focus').waitFor({timeout:8000});
    const contextText = await recipient.locator(".fd-reference-context").innerText();
    assert.match(contextText,/2 not evaluated/);
    assert.match(contextText,/youki-dev\/youki/);
    assert.match(contextText,/Separate check .*test-basic .*Passed/);
    assert.ok(await reviewVisible(recipient),"opening the shared link should reveal the cited lines without scrolling");
    if (capture) await recipient.screenshot({path:join(capture,"recipient-"+width+".png")});
    await recipient.close();
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({state:"hidden"});
    await home();
    assert.match(await page.locator(".fd-overline").first().innerText(),/712 linked publications/);
    await check("restored-population");
    await page.goto("https://example.test/apache/");
    await find("arrow");
    await link(/Arrow.*Go.*Project language/i).click();
    await link(/Compare .* results/).click();
    await page.locator(".fd-result").first().waitFor();
    assert.equal(await page.locator(".fd-tools select").inputValue(),"language");
    await check("arrow-peers");
    if (process.argv.includes("--inventory")) {
      await inventory(page,JSON.parse(readFileSync(join(apache,"report.json"))));
      await page.goto("https://example.test/");
      await inventory(page,snapshot);
    }
    assert.deepEqual(errors,[]);
    console.log("Portfolio tasks passed at",width);
    await context.close();
  }
} finally {
  await browser.close();
}

// Optional exhaustive sweep for these flat, frozen examples. Construct expected
// headings and publisher names from the original artifacts, independently of
// the reader. The six tasks above exercise real links and browser history.
async function inventory(page, report) {
  const paths = [];
  const encode = encodeURIComponent;
  const parent = { key:"", title:report.portal, report };
  for (const {key,title,report:doc,digest} of [parent,...report.children]) {
    const source = key ? "child:"+JSON.stringify([key]) : "local";
    const qualify = id => encode(key ? "@"+encode(key)+"/"+id : id);
    paths.push(["overview?source="+encode(source),title,digest || "Report snapshot"]);
    for (const [id,record] of Object.entries(doc.entities)) {
      paths.push(["entity/"+qualify(id),record.fields.title,title]);
    }
    for (const [name,card] of Object.entries(doc.scorecards)) {
      paths.push(["scorecard/"+qualify(name),card.title,title]);
      for (const rule of Object.keys(card.rules)) {
        paths.push(["rule/"+qualify(name)+"/"+encode(rule),card.title+" / "+rule,title]);
      }
    }
  }
  await page.locator("main h2").first().waitFor();
  for (let start=0; start<paths.length; start+=80) {
    await page.evaluate(async batch => {
      for (const [path,title,publisher] of batch) {
        history.replaceState(null,"","#"+path);
        window.dispatchEvent(new HashChangeEvent("hashchange"));
        // Let Vue flush navigation and the focus update without reloading
        // the multi-megabyte artifact for every record.
        await new Promise(resolve => queueMicrotask(resolve));
        const heading = document.querySelector("main h2")?.textContent.trim();
        if (heading !== title || !document.querySelector("main")?.textContent.includes(publisher)) {
          throw new Error(`On ${path}, expected "${title}" from "${publisher}", got heading "${heading}"`);
        }
        if (document.documentElement.scrollWidth > innerWidth) throw new Error("Horizontal overflow on "+path);
      }
    },paths.slice(start,start+80));
  }
  console.log(report.portal, paths.length, "detail routes passed at",page.viewportSize().width);
}
