// Node.js 24, Lighthouse 13.6.0, and Chrome or Chromium on PATH.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
const cli = process.env.LIGHTHOUSE_BIN || "lighthouse";
const output = await mkdtemp(join(tmpdir(), "budget-pair-"));
const budget = 90;
let delayed = false;
const server = createServer((_req, res) => {
  res.writeHead(200, {
    "Content-Type": "text/html",
    "Cache-Control": "no-store",
  });
  const delayPaint = delayed
    ? "<script>const end = performance.now() + 4000; while (performance.now() < end) {}</script>"
    : "";
  res.end(
    `<!doctype html><html lang="en"><head><meta name="viewport" content="width=device-width, initial-scale=1"><title>Budget fixture</title>${delayPaint}</head><body><main><h1>Checkout</h1><p>Order 52 is ready.</p></main></body></html>`,
  );
});
await new Promise((resolve, reject) => {
  server.on("error", reject);
  server.listen(0, "127.0.0.1", resolve);
});
const url = `http://127.0.0.1:${server.address().port}/checkout`;
console.error("Full reports:", output);
const observations = [];
try {
  for (const variant of ["clean", "regressed"]) {
    delayed = variant === "regressed";
    const samples = [];
    for (let i = 1; i <= 3; i++) {
      const file = join(output, `${variant}-${i}.json`);
      await run(cli, [
        url,
        "--only-categories=performance",
        "--output=json",
        "--output-path=" + file,
        "--quiet",
        "--chrome-flags=" + (process.env.CHROME_FLAGS || "--headless"),
      ]);
      const report = JSON.parse(await readFile(file, "utf8"));
      assert.equal(report.runtimeError, undefined, "Discard failed captures");
      assert.equal(report.lighthouseVersion, "13.6.0");
      assert.equal(report.configSettings.formFactor, "mobile");
      const score = report.categories.performance.score;
      assert.ok(Number.isFinite(score), "Expected a numeric performance score");
      samples.push(Math.round(score * 100));
      console.error(variant, i, samples.at(-1));
      if (i === 1 && variant === "clean") {
        console.error("Browser:", report.environment.hostUserAgent);
      }
    }
    const median = [...samples].sort((a, b) => a - b)[1];
    observations.push({
      variant,
      samples,
      median,
      meetsBudget: median >= budget,
    });
  }
} finally {
  server.close();
}
console.log(
  JSON.stringify({ lighthouse: "13.6.0", budget, observations }, null, 2),
);
assert.equal(
  observations[0].meetsBudget,
  true,
  "Clean fixture missed the budget",
);
assert.equal(
  observations[1].meetsBudget,
  false,
  "Delayed fixture failed to trigger the budget",
);
