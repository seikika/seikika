// Supply a trusted, self-contained previous production report. Do not fetch
// "latest" in a test. The same saved bytes must be available during rollback.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { openFgaEdition, standalone } from "../../site/src/lib/report-edition.mjs";
import { launchChromium } from "./chromium.mjs";

const previous = readFileSync(process.argv[2], "utf8");
const element = /(<script\b(?=[^>]*\bid="seikika-report-data")[^>]*>)([\s\S]*?)<\/script>/;
const previousData = JSON.parse(previous.match(element)[2]);
const old = data => previous.replace(element, (_,open) =>
  open + JSON.stringify(data).replaceAll("<","\\u003c") + "</script>");
const current = openFgaEdition();
const route = "overview?view=outcomes&outcome=fail&card=ci-security&rule=pinned-to-sha";
const browser = await launchChromium();
try {
  for (const [reader, render] of [["previous",old],["candidate",standalone]]) {
    const errors = [];
    const page = await browser.newPage({serviceWorkers:"block"});
    page.on("pageerror",e => errors.push(e.message));
    page.setDefaultTimeout(45000);
    let html;
    await page.route("**/*",r => r.request().resourceType() === "document" ?
      r.fulfill({body:html,contentType:"text/html"}) : r.abort());
    const open = async (name,body,hash) => {
      html = body;
      await page.goto("https://reader.invalid/"+name+"#"+hash);
      await page.locator("h1").first().waitFor();
    };
    await open("previous",reader === "previous" ? previous : render(previousData),"overview");
    assert.match(await page.locator("body").innerText(),/Seikika/i);
    const card = Object.keys(previousData.scorecards).find(name => previousData.scorecards[name].role !== "meta");
    await page.evaluate(name => { location.hash = "scorecard/"+encodeURIComponent(name); },card);
    await page.locator(".jumpbar").first().waitFor();
    console.log(reader,"reader opened previous report and scorecard",card);

    await open("candidate",render(current),route);
    const items = page.locator(".branch .tree li");
    await items.nth(1).waitFor();
    assert.equal(await items.count(),2);
    const release = items.filter({hasText:"release.yaml"});
    assert.equal(await release.count(),1);
    const oldLink = route+"&entity="+encodeURIComponent("workflow:.github/workflows/release.yaml");
    if (reader === "candidate") {
      await release.getByRole("button",{name:"Share finding"}).click();
      const hash = new URL(await page.getByLabel("View link").inputValue()).hash;
      assert.match(hash,/view=finding&.*&edition=[a-f0-9]{64}$/);
      await page.keyboard.press("Escape");
      await page.goto("https://reader.invalid/candidate"+hash);
      await page.getByText("Matching report data.",{exact:true}).waitFor();
      assert.equal(await release.count(),1);
      await open("drift",render({...current,editionNote:"Another edition"}),hash.slice(1));
      await page.getByText("Different report data",{exact:true}).waitFor();
      assert.equal(await items.count(),0);
    } else {
      // An unaware reader must not reinterpret a pin as a current finding.
      await page.evaluate(hash => { location.hash = hash; },
        oldLink.replace("view=outcomes","view=finding")+"&edition=wrong");
      await page.locator(".report-overview").waitFor();
      assert.equal(await items.count(),0);
    }
    await page.evaluate(hash => { location.hash = hash; },oldLink);
    await release.waitFor();
    // Production selected the rule, before the reader supported entity links.
    assert.equal(await items.count(),reader === "previous" ? 2 : 1);
    assert.deepEqual(errors,[]);
    console.log(reader,"reader opened candidate report, preserved rule navigation and handled edition drift");
    await page.close();
  }
} finally { await browser.close(); }
