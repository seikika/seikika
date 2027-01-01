// Local fixture audits. Install this directory's locked dev dependencies separately from the SDK.
import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import lighthouse from "lighthouse";
import puppeteer from "puppeteer-core";
import { close, id, listen, reportProxy, routeUrls, withCatalogFixture } from "./fixture.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const binary = resolve(process.env.SEIKIKA_BIN ?? join(root, "target/debug/seikika"));
const count = Number(process.env.BENCH_REPOS ?? 0);
const runs = Number(process.env.LIGHTHOUSE_RUNS ?? 5);
assert(Number.isSafeInteger(runs) && runs >= 1 && runs % 2 === 1, "Choose an odd number of repetitions");
const minimum = { performance: 90, accessibility: 95, "best-practices": 90 };
const flags = {
  logLevel: "error",
  formFactor: "mobile",
  throttlingMethod: "simulate",
  locale: "en-US",
  onlyCategories: [...Object.keys(minimum), "seo"],
};
const output = process.env.LIGHTHOUSE_REPORT_DIR;
if (output) await mkdir(output, { recursive: true });

assert(
  process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
  "Set PLAYWRIGHT_CHROMIUM_EXECUTABLE to the pinned local Chromium binary",
);
const browser = await puppeteer.launch({
  executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
  headless: true,
  args: process.env.LIGHTHOUSE_FIXTURE_NO_SANDBOX === "1" ? ["--no-sandbox"] : [],
});
try {
  const summary = { chromium: await browser.version(), addedRepos: count, runs, minimum, routes: {} };
  if (process.env.LIGHTHOUSE_EXPECT_CHROME) assert.equal(summary.chromium, process.env.LIGHTHOUSE_EXPECT_CHROME);
  const failures = [];
  const proxyMode = process.env.BENCH_PROXY;
  assert(!proxyMode || ["identity", "gzip-report"].includes(proxyMode));
  summary.reportProxy = proxyMode ?? "none";
  await withCatalogFixture(binary, count, async (origin, exportUrl) => {
    const proxy = proxyMode ? reportProxy(origin, proxyMode) : null;
    try {
      if (proxy) await listen(proxy);
      const urls = routeUrls(proxy ? "http://127.0.0.1:" + proxy.address().port : origin, exportUrl);
      urls.hostedExport = urls.offline.replace("/report.html", "/hosted.html");
      urls.localExport = urls.offline;
      const selected = process.env.LIGHTHOUSE_ROUTES?.split(",") ?? [
        "entity",
        "search",
        "hostedExport",
        "localExport",
      ];
      assert(
        selected.length && selected.every((route) => Object.hasOwn(urls, route)),
        "Unknown Lighthouse route",
      );
      for (const route of selected) {
        const url = urls[route];
        const settings = route === "localExport" ? { ...flags, throttlingMethod: "provided" } : flags;
        const samples = [];
        for (let i = 0; i < runs; i++) {
          // Isolate runs from cached assets and viewer state. Keep the audited tab to verify its content.
          const context = await browser.createBrowserContext();
          try {
            const page = await context.newPage();
            const { lhr } = await lighthouse(url, settings, undefined, page);
            assert(!lhr.runtimeError, JSON.stringify(lhr.runtimeError));
            if (output) await writeFile(join(output, route + "-" + (i + 1) + ".json"), JSON.stringify(lhr));
            if (route === "search") {
              await page.waitForFunction(() =>
                [...document.querySelectorAll('[role="region"][aria-label="Search results"] tbody a')].some(
                  (a) => a.getClientRects().length > 0 && a.textContent.trim() && a.hash.startsWith("#entity/"),
                ),
              );
            } else {
              await page.waitForFunction(() =>
                document
                  .querySelector('[data-catalog-extension="example/release-time"]')
                  ?.shadowRoot?.querySelector("button"),
              );
              assert(decodeURIComponent(page.url()).includes(id));
            }
            const scores = Object.fromEntries(
              Object.entries(lhr.categories).map(([name, c]) => {
                assert(Number.isFinite(c.score), "missing " + name + " score");
                return [name, Math.round(100 * c.score)];
              }),
            );
            const metrics = Object.fromEntries(
              [
                "first-contentful-paint",
                "largest-contentful-paint",
                "total-blocking-time",
                "cumulative-layout-shift",
              ].map((key) => [key, lhr.audits[key].numericValue]),
            );
            const requests = lhr.audits["network-requests"].details.items;
            const document = requests.find((request) => request.resourceType === "Document");
            assert(document?.resourceSize > 0);
            if (route === "hostedExport") assert(document.transferSize < document.resourceSize);
            samples.push({ scores, metrics, documentTransferBytes: document.transferSize });
            summary.lighthouse = lhr.lighthouseVersion;
            if (settings.throttlingMethod === "simulate")
              summary.simulatedThrottling = lhr.configSettings.throttling;
            console.error(route, i + 1, scores);
          } finally {
            await context.close();
          }
        }
        const medians = Object.fromEntries(
          Object.keys(samples[0].scores).map((key) => [
            key,
            samples.map((s) => s.scores[key]).sort((a, b) => a - b)[Math.floor(runs / 2)],
          ]),
        );
        summary.routes[route] = { throttlingMethod: settings.throttlingMethod, medians, samples };
        for (const [category, limit] of Object.entries(minimum)) {
          if (medians[category] < limit)
            failures.push(route + " " + category + " " + medians[category] + " < " + limit);
        }
      }
    } finally {
      if (proxy?.listening) await close(proxy);
    }
  });
  console.log(JSON.stringify(summary, null, 2));
  if (failures.length) {
    console.error("Below Lighthouse budgets:", failures.join(", "));
    process.exitCode = 1;
  }
} finally {
  await browser.close();
}
