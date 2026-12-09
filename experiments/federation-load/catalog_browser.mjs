// Audit the embedded catalog with a fresh Chromium profile for each navigation.
import { writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [url, rows, visibleFields, output] = process.argv.slice(2);
const requireTool = createRequire(join(process.env.LIGHTHOUSE_TOOLS, "package.json"));
const { default: puppeteer } = await import(pathToFileURL(requireTool.resolve("puppeteer-core")));
const lighthousePath = requireTool.resolve("lighthouse");
const { navigation, generateReport } = await import(pathToFileURL(lighthousePath));
const { default: desktop } = await import(new URL("./config/desktop-config.js", pathToFileURL(lighthousePath)));

const browser = await puppeteer.launch({
  executablePath: process.env.CHROME_PATH,
  args: ["--disable-dev-shm-usage", ...(process.env.CHROME_NO_SANDBOX === "1" ? ["--no-sandbox"] : [])],
});
try {
  const page = await browser.newPage();
  const auth = { Authorization: "Bearer " + process.env.CATALOG_LOAD_READER };
  // Only the isolated portal receives the ephemeral benchmark credential.
  await page.setRequestInterception(true);
  page.on("request", request => {
    const local = new URL(request.url()).origin === new URL(url).origin;
    return local ? request.continue({ headers: { ...request.headers(), ...auth } }) : request.abort();
  });
  await page.evaluateOnNewDocument((expected, extraColumns) => {
    localStorage.setItem("seikika.grid.v1:kind:Service", JSON.stringify({
      grouping: ["source", "f:region", "f:team"], pinned: ["name"],
      columnVisibility: Object.fromEntries(Array.from({ length: extraColumns }, (_, index) =>
        ["f:field" + String(index).padStart(4, "0"), true])),
    }));
    const observer = new MutationObserver(() => {
      const grid = document.querySelector(".data-grid");
      if (grid?.querySelectorAll(".grid-chips button").length !== 3 ||
          !grid.querySelector(`tbody tr[data-group] button[aria-expanded=false]`) ||
          !grid.querySelector(".grid-count")?.textContent?.includes(` of ${expected} rows`)) return;
      observer.disconnect();
      requestAnimationFrame(() => requestAnimationFrame(() => performance.mark("catalog-grid-ready")));
    });
    observer.observe(document, { childList: true, subtree: true, characterData: true });
  }, Number(rows).toLocaleString("en-US"), Number(visibleFields));

  const result = await navigation(page, url, {
    config: desktop,
    flags: { onlyCategories: ["performance"], throttlingMethod: "provided", logLevel: "error", maxWaitForLoad: 45000 },
  });
  const lhr = result.lhr;
  await writeFile(output + ".lhr.json", JSON.stringify(lhr));
  await writeFile(output + ".html", generateReport(lhr, "html"));
  if (lhr.runtimeError || lhr.categories.performance.score == null) {
    throw new Error(lhr.runtimeError?.message ?? "Lighthouse produced no performance score");
  }

  const ready = await page.waitForFunction(() => performance.getEntriesByName("catalog-grid-ready")[0]?.startTime,
    { timeout: 45000 });
  const gridReadyMs = await ready.jsonValue();

  // Expand the first source, then its first region, then its first team and verify a leaf rendered.
  const expansionMs = [];
  for (const [depth, next] of [[1, 2], [2, 3], [3, 0]]) {
    const selector = depth === 1 ? "tr[data-group] .group-toggle" :
      `tr[data-group]:has(.grid-level) .group-toggle`;
    const button = await page.waitForFunction((s, level) =>
      [...document.querySelectorAll(s)].find(el => el.getAttribute("aria-expanded") === "false" &&
        (el.parentElement.querySelector(".grid-level")?.textContent.trim() ?? "") ===
          (level === 1 ? "" : `Level ${level}.`)), {}, selector, depth);
    await page.evaluate(el => {
      el.addEventListener("click", () => performance.mark("catalog-expand-start"), { capture: true, once: true });
    }, button);
    await button.asElement().click();
    const elapsed = await page.waitForFunction(level => {
      const found = level === 0 ? document.querySelector("tbody tr[data-index]:not([data-group])") :
        [...document.querySelectorAll(".grid-level")].find(el => el.textContent.trim() === `Level ${level}.`);
      if (!found) return false;
      const start = performance.getEntriesByName("catalog-expand-start").at(-1);
      return start ? performance.now() - start.startTime : false;
    }, { timeout: 10000 }, next);
    expansionMs.push(await elapsed.jsonValue());
  }

  const metric = id => lhr.audits[id]?.numericValue ?? null;
  const reportRequest = await page.evaluate(() => performance.getEntriesByType("resource")
    .find(entry => new URL(entry.name).pathname === "/v1/views/report")?.toJSON());
  console.log(JSON.stringify({
    chrome: await browser.version(), lighthouse: lhr.lighthouseVersion,
    score: lhr.categories.performance.score * 100, gridReadyMs, expansionMs,
    lcpMs: metric("largest-contentful-paint"), tbtMs: metric("total-blocking-time"),
    documentTtfbMs: metric("server-response-time"), reportFetchMs: reportRequest?.duration ?? null,
    reportTransferBytes: reportRequest?.transferSize ?? null,
  }));
} finally {
  await browser.close();
}
