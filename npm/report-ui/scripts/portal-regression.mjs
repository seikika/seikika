import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { once } from "node:events";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { launchChromium } from "./chromium.mjs";
import { checkPortalFederation } from "./portal-federation.mjs";
import { checkJudgmentProvenance } from "./portal-judgment-provenance.mjs";
import { checkMixedCollections } from "./portal-collections.mjs";
import { checkDiagramDelivery, checkOffline } from "./portal-bundle.mjs";

// Serve the same frontend built for the Rust server. Playwright supplies the report responses.
const root = fileURLToPath(new URL("../../../crates/seikika-api/ui-dist", import.meta.url));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const server = createServer(async (request, response) => {
  try {
    const path = new URL(request.url, "http://localhost").pathname;
    const file = resolve(root, "." + decodeURIComponent(path === "/" ? "/index.html" : path));
    if (!file.startsWith(root + sep)) return response.writeHead(404).end();
    const contents = await readFile(file);
    response.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream" }).end(contents);
  } catch {
    response.writeHead(404).end();
  }
});

let browser;
try {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  browser = await launchChromium();
  await checkOffline(browser);
  await checkDiagramDelivery(browser);
  await checkPortalFederation(browser, "http://127.0.0.1:" + server.address().port);
  await checkEntityProvenance(browser, "http://127.0.0.1:" + server.address().port);
  await checkJudgmentProvenance(browser, "http://127.0.0.1:" + server.address().port);
  await checkMixedCollections(browser, "http://127.0.0.1:" + server.address().port);
  console.log("Offline export, diagram delivery, portal focus, federation, judgment provenance and mixed collections passed");
} finally {
  await browser?.close();
  server.close();
}

async function checkEntityProvenance(browser, origin) {
  const id = "crate:example";
  const report = {
    portal: "Fixture", viewerMethod: "guest", snapshot: 13,
    catalog: { Crate: [id] }, scorecards: {}, scores: {},
    pageTemplates: { guide: { sections: [{ id: "fields", blocks: [{ fields: {} }] }] } },
    kinds: { Crate: { fields: {
      codeLines: { type: "integer" },
      testCount: { type: "integer" },
      density: { type: "integer", description: "Number of tests per 1,000 lines.",
        computedInputs: ["codeLines", "testCount", "privateCount"],
        definitionSource: { file: "fragments/metrics.yaml", package: "crate-standards", version: "1.0.0" } },
    } } },
    entities: { [id]: {
      fields: { codeLines: 2000, testCount: 14, density: 7, privateCount: { redacted: true } },
      provenance: { codeLines: "connector:workspace", testCount: "connector:workspace", density: "computed" },
    } },
  };
  for (const width of [1280, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 844 }, hasTouch: width === 390 });
    try {
      await page.route(url => url.pathname === "/v1/views/home", route => route.fulfill({ json: report }));
      await page.goto(new URL("#entity/" + encodeURIComponent(id), origin).href);
      const description = page.getByRole("button", { name: "Describe Density" });
      await description.click();
      await page.getByText("Number of tests per 1,000 lines.", { exact: true }).waitFor();
      const trigger = page.getByRole("button", { name: "View provenance for Density" });
      await trigger.click();
      const dialog = page.getByRole("dialog", { name: "Density" });
      const inputs = dialog.getByRole("group", { name: "Value sources" });
      await inputs.getByRole("button", { name: /Code lines 2,000/ }).waitFor();
      await inputs.getByRole("button", { name: /Test count 14/ }).waitFor();
      if (await inputs.getByText("Private count").count()) throw new Error("Redacted fields must stay out of the graph");
      await dialog.getByRole("button", { name: /Definition source Density crate-standards 1.0.0/ }).click();
      await dialog.getByText(/fragments\/metrics.yaml/).waitFor();
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
      await trigger.waitFor();
      if (!await trigger.evaluate(node => node === document.activeElement)) throw new Error("Closing provenance must restore focus");
    } finally {
      await page.close();
    }
  }
}
