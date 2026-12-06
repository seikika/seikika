import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { once } from "node:events";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { checkPortalFederation } from "./portal-federation.mjs";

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
  browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
  await checkPortalFederation(browser, "http://127.0.0.1:" + server.address().port);
  console.log("Portal focus and federation regressions passed");
} finally {
  await browser?.close();
  server.close();
}
