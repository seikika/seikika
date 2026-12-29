// Fixture-only benchmark. Run against a locally built CLI with the example extensions configured.
import assert from "node:assert/strict";
import { cpus } from "node:os";
import { resolve } from "node:path";
import { performance } from "node:perf_hooks";
import { gzipSync } from "node:zlib";
import { launchChromium } from "./chromium.mjs";
import {
  close,
  id,
  listen,
  reportProxy,
  routeUrls,
  viewer,
  withCatalogFixture,
} from "../../../examples/catalog-ui-extensions/performance/fixture.mjs";

const binary = resolve(process.env.SEIKIKA_BIN ?? "target/debug/seikika");
const sizes = (process.env.BENCH_SIZES ?? "0,100,1000").split(",").map(Number);
const runs = Number(process.env.BENCH_RUNS ?? 5);
const shaped = process.env.BENCH_NETWORK === "shaped";
assert(sizes.every((n) => Number.isSafeInteger(n) && n >= 0) && Number.isSafeInteger(runs) && runs > 0);
assert(process.env.SEIKIKA_OPENFGA_BIN, "Set SEIKIKA_OPENFGA_BIN to the local fixture service");
const proxyMode = process.env.BENCH_PROXY;
assert(!proxyMode || ["identity", "gzip-report"].includes(proxyMode));
const search = "/v1/entities?q=repo&limit=50";
const endpoints = {
  report: "/v1/views/report?partial=true",
  entity: "/v1/views/entity/" + encodeURIComponent(id),
  search,
  projected: search + "&fields=title,displayName,ownership,owner",
};
function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}
async function browserSample(browser, url, mode) {
  const context = await browser.newContext({ serviceWorkers: "block", viewport: { width: 1280, height: 900 } });
  try {
    const page = await context.newPage();
    const searches = [];
    page.on("response", response => {
      if (new URL(response.url()).pathname === "/v1/graphql" && response.request().postDataJSON().operationName === "Search") {
        searches.push(response.request().sizes());
      }
    });
    if (shaped) {
      const session = await context.newCDPSession(page);
      await session.send("Network.enable");
      await session.send("Network.emulateNetworkConditions", {
        offline: false,
        latency: 40,
        downloadThroughput: 1250000,
        uploadThroughput: 1250000,
      });
    }
    await page.addInitScript((mode) => {
      const selector = mode === "search" ? '.data-grid tbody a[href^="#entity/"]' : "#report-body dt";
      const firstData = new MutationObserver(() => {
        if (!document.querySelector(selector)) return;
        performance.mark("catalog-bench-ready");
        firstData.disconnect();
        if (mode !== "search") {
          const checkWidget = () => {
            const field = document.querySelector('[data-catalog-extension="example/release-time"]');
            if (field?.shadowRoot?.querySelector("button")) performance.mark("catalog-bench-widget");
            else requestAnimationFrame(checkWidget);
          };
          requestAnimationFrame(checkWidget);
        }
      });
      firstData.observe(document, { childList: true, subtree: true });
    }, mode);
    await page.goto(url, { waitUntil: "commit" });
    await page.waitForFunction(() => performance.getEntriesByName("catalog-bench-ready").length);
    if (mode !== "search")
      await page.waitForFunction(() => performance.getEntriesByName("catalog-bench-widget").length);
    await page.waitForLoadState("networkidle");
    const cold = await page.evaluate(() => {
      const resources = performance.getEntriesByType("resource");
      const bytes = (match) =>
        resources
          .filter((r) => match.test(new URL(r.name).pathname))
          .reduce((sum, r) => sum + r.encodedBodySize, 0);
      return {
        readyMs: Math.round(performance.getEntriesByName("catalog-bench-ready")[0].startTime),
        widgetMs: Math.round(performance.getEntriesByName("catalog-bench-widget")[0]?.startTime) || undefined,
        reportBytes: bytes(/^\/v1\/views\/report$/),
        searchBytes: bytes(/^\/v1\/entities$/),
        extensionBytes: bytes(/\/catalog\.[^/]+\.js$/),
        requests: resources.length,
        documentBytes: performance.getEntriesByType("navigation")[0].encodedBodySize,
      };
    });
    for (const sizes of await Promise.all(searches)) cold.searchBytes += sizes.responseBodySize;
    if (mode !== "entity") return cold;
    await page.evaluate(() => {
      location.hash = "entity/group%3Apayments";
    });
    await page.locator('[data-catalog-extension="example/group-grid"]').waitFor();
    await page.waitForLoadState("networkidle");
    const revisitWidgetMs = await page.evaluate(
      () =>
        new Promise((resolve, reject) => {
          performance.clearResourceTimings();
          const start = performance.now();
          location.hash = "entity/repository%3Apayments-api";
          function check() {
            const field = document.querySelector('[data-catalog-extension="example/release-time"]');
            if (field?.shadowRoot?.querySelector("button")) resolve(Math.round(performance.now() - start));
            else if (performance.now() - start > 30000) reject(new Error("Revisit did not mount the UTC widget"));
            else requestAnimationFrame(check);
          }
          requestAnimationFrame(check);
        }),
    );
    await page.waitForLoadState("networkidle");
    const revisitReportRequests = await page.evaluate(
      () =>
        performance
          .getEntriesByType("resource")
          .filter((entry) => new URL(entry.name).pathname === "/v1/views/report").length,
    );
    return { ...cold, revisitWidgetMs, revisitReportRequests };
  } finally {
    await context.close();
  }
}

async function measure(browser, count) {
  return withCatalogFixture(binary, count, async (origin, exportUrl) => {
    let proxy;
    try {
      const api = {},
        routes = {};
      let catalogEntities, expectedSearch;
      const displayed = (item) => ({
        id: item.id,
        title: item.fields.title ?? item.fields.displayName,
        owner: item.fields.ownership?.owner ?? item.fields.owner,
        status: item.fields.ownership?.status,
      });
      for (const [name, path] of Object.entries(endpoints)) {
        const times = [];
        for (let i = 0; i <= runs; i++) {
          const start = performance.now();
          const res = await fetch(origin + path, { headers: { "x-seikika-user": viewer } });
          const body = Buffer.from(await res.arrayBuffer());
          const elapsed = performance.now() - start;
          assert.equal(res.status, 200, body.toString().slice(0, 160));
          if (i) times.push(+elapsed.toFixed(1));
          if (!i) {
            const payload = JSON.parse(body);
            if (name === "report") {
              catalogEntities = Object.values(payload.catalog).flat().length;
              assert.equal(
                payload.catalog.Repository.length,
                count + 5,
                "expected reference and generated repositories",
              );
            }
            api[name] = {
              bytes: body.length,
              gzipBytes: gzipSync(body).length,
              rows: payload.items?.length,
              contentEncoding: res.headers.get("content-encoding"),
            };
            if (name === "search") expectedSearch = payload.items.map(displayed);
            if (name === "projected") assert.deepEqual(payload.items.map(displayed), expectedSearch);
            if (name === "report")
              api[name].largestSections = Object.fromEntries(
                Object.entries(payload)
                  .map(([key, value]) => [key, Buffer.byteLength(JSON.stringify(value))])
                  .sort((a, b) => b[1] - a[1])
                  .slice(0, 5),
              );
          }
        }
        Object.assign(api[name], { medianMs: median(times), samplesMs: times });
      }
      let browserOrigin = origin;
      if (proxyMode) {
        proxy = reportProxy(origin, proxyMode);
        await listen(proxy);
        browserOrigin = "http://127.0.0.1:" + proxy.address().port;
      }
      for (const [mode, url] of Object.entries(routeUrls(browserOrigin, exportUrl))) {
        const samples = [];
        for (let i = 0; i < runs; i++) samples.push(await browserSample(browser, url, mode));
        routes[mode] = { medianReadyMs: median(samples.map((s) => s.readyMs)), samples };
      }
      return { addedRepos: count, catalogEntities, api, routes };
    } finally {
      if (proxy?.listening) await close(proxy);
    }
  });
}
const browser = await launchChromium();
try {
  const results = [];
  for (const size of sizes) {
    console.error("Measuring", size, "additional repositories");
    results.push(await measure(browser, size));
  }
  console.log(
    JSON.stringify(
      {
        label: process.env.BENCH_LABEL,
        chromium: browser.version(),
        node: process.version,
        cpu: cpus()[0].model,
        runs,
        proxy: proxyMode ?? "none",
        network: shaped ? "browser 40 ms, 10 Mbps; API loopback" : "loopback",
        viewer,
        results,
      },
      null,
      2,
    ),
  );
} finally {
  await browser.close();
}
