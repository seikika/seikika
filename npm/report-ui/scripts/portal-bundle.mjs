import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Script } from "node:vm";
import { mermaidDelivery } from "../../ui/scripts/delivery.mjs";
import { fixture, layout, observe } from "./product.mjs";

const read = file => readFile(new URL(file, import.meta.url), "utf8");

// Exercise the stock shared client without a server, an API or a module loader.
export async function checkOffline(browser) {
  const client = await read("../../../crates/seikika-cli/report-dist/seikika-report.js");
  new Script(client);
  const facts = await observe(browser, fixture(), "#catalog/Doc?view=cards&level=none", 1280, layout);
  assert.deepEqual(facts, {
    cards_count_correct: true, cards_ids_exact: true,
    grid_count_correct: true, grid_ids_exact: true,
  });
}

// Intercept every request. CI must neither rely on the CDN nor send it test traffic.
export async function checkDiagramDelivery(browser) {
  const { version } = JSON.parse(await read("../../ui/node_modules/mermaid/package.json"));
  const library = await read("../../ui/node_modules/mermaid/dist/mermaid.min.js");
  const driver = await read("../../ui/src/diagram-frame.js");
  for (const mode of ["mirror", "jsdelivr"]) {
    const { script, policy } = mermaidDelivery(mode, version, library);
    for (const failure of ["none", "integrity", "cors", "unavailable"]) {
      const page = await browser.newPage();
      try {
        const origin = "https://portal.test";
        const url = new URL(script.match(/src="([^"]+)"/)[1], origin).href;
        const requests = [];
        const blocked = [];
        await page.route("**/*", async route => {
          const request = route.request();
          switch (request.url()) {
            case origin + "/":
              return route.fulfill({ contentType: "text/html", body:
                '<script>onmessage=e=>window.reply=e.data</script><iframe src="/diagram" sandbox="allow-scripts"></iframe>' });
            case origin + "/diagram":
              return route.fulfill({ contentType: "text/html", headers: { "Content-Security-Policy": policy },
                body: '<!doctype html><meta charset="utf-8"><body>' + script + '<script src="/driver.js"></script>' });
            case origin + "/driver.js":
              return route.fulfill({ contentType: "text/javascript", body: driver });
            case url:
              requests.push(await request.allHeaders());
              if (failure === "unavailable") return route.abort();
              return route.fulfill({ contentType: "text/javascript", headers: { "Access-Control-Allow-Origin": failure === "cors" ? "https://other.test" : "*" },
                body: failure === "integrity" ? library + " " : library });
            default:
              blocked.push(request.url());
              return route.abort();
          }
        });
        await page.goto(origin);
        await page.waitForFunction(() => typeof window.reply?.ready === "boolean");
        assert.equal(await page.evaluate(() => window.reply.ready), failure === "none", mode + " " + failure);
        assert.equal(await page.frames()[1].evaluate(() => window.origin), "null");
        if (failure === "none") {
          await page.evaluate(() => frames[0].postMessage({ id: 1, source: "graph LR\n A --> B" }, "*"));
          await page.waitForFunction(() => window.reply?.id === 1);
          assert.match(await page.evaluate(() => window.reply.svg), /<svg/);
        }
        assert.equal(requests.length, 1);
        assert.equal(requests[0].referer, undefined);
        assert.equal(requests[0].cookie, undefined);
        assert.deepEqual(blocked, []);
      } finally {
        await page.close();
      }
    }
  }
}
