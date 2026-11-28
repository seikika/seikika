# Lighthouse release checks

Audit the signed-in Payments API page, live catalog search, and two delivery modes for the same standalone CLI export. The suite starts a local fixture portal with OpenFGA, launches Chromium, and keeps every result on the runner. Each navigation uses a fresh browser context. After each audit the test inspects that same tab for a catalog result or the mounted datetime control. A fast sign-in page, loading state or error document cannot satisfy the test.

## Run

From the repository root, with Node 24, the workspace dependencies, a local fixture OpenFGA executable and Chromium installed:

```sh
export SEIKIKA_OPENFGA_BIN=/absolute/path/to/openfga
export PLAYWRIGHT_CHROMIUM_EXECUTABLE=/absolute/path/to/chromium
examples/catalog-ui-extensions/check.sh
perf=examples/catalog-ui-extensions/performance
npm --prefix "$perf" ci --ignore-scripts --no-fund
node "$perf/lighthouse.mjs" > reference-scores.json
BENCH_REPOS=1000 node "$perf/lighthouse.mjs" > larger-catalog-scores.json
```

The script needs the extension-enabled binary produced by the example check. Set `SEIKIKA_BIN` to audit a preserved build. The optional test-only npm lockfile pins Lighthouse and Puppeteer separately from the packages consumers install. The normal Chrome sandbox is the default. The managed fixture runner used `LIGHTHOUSE_FIXTURE_NO_SANDBOX=1` inside its isolated container. Keep that setting confined to synthetic loopback runs on an isolated host.

| Route selector | What Lighthouse audits |
| --- | --- |
| `entity` | The authenticated live deep link, including the server-rendered entity heading, full report, local authorization, and catalog extensions. |
| `search` | A direct authenticated search with real results, the report and the projected search response. |
| `hostedExport` | The real single-file export served with HTTP gzip. The harness verifies that the transferred document was compressed. |
| `localExport` | The same file over loopback, without an imposed network or CPU slowdown. This represents opening a downloaded report and avoids managed Chromium file navigation. |
| `offline` | **Additional stress profile.** Serves the same file without compression over simulated mobile data. Select explicitly to evaluate a host serving raw HTML. |

The first four are the default release profiles. All routes except `localExport` use the pinned Lighthouse mobile simulated slow-4G and CPU preset. Five runs per route give a median for each category. The gate requires performance ≥90, accessibility ≥95 and best practices ≥90 for each selected route. SEO is recorded for inspection. Crawling policy belongs to the operator of a private portal. The script writes JSON and returns a nonzero status for a missed budget. A navigation, content or runtime failure also fails the job.

The input and assertions are repeatable. CPU scheduling, garbage collection and browser versions still affect timings. Preserve the per-run scores, use the same Chromium binary and compare like profiles. Pin the runner image and use `LIGHTHOUSE_EXPECT_CHROME` to fail immediately on a browser mismatch. Five local measurements support a median comparison; they do not establish a production percentile. [Lighthouse scoring](https://developer.chrome.com/docs/lighthouse/performance/performance-scoring) · [Lighthouse CI aggregation](https://github.com/GoogleChrome/lighthouse-ci/blob/main/docs/configuration.md)

## Diagnose a miss

```sh
# Write full Lighthouse JSON reports to a local, access-controlled directory.
LIGHTHOUSE_REPORT_DIR="$PWD/lighthouse-local" LIGHTHOUSE_ROUTES=entity,search \
  node "$perf/lighthouse.mjs" > live-scores.json

# Explicit stress profile for a raw single-file download on a slow mobile link.
BENCH_REPOS=1000 LIGHTHOUSE_ROUTES=offline node "$perf/lighthouse.mjs" > raw-export.json

# Paired local test of front-proxy gzip on the authorized report only.
for encoding in identity gzip-report; do
  BENCH_REPOS=1000 BENCH_PROXY="$encoding" LIGHTHOUSE_ROUTES=entity,search \
    node "$perf/lighthouse.mjs" > "proxy-$encoding.json"
done
```

Full Lighthouse reports can contain page screenshots, URLs and visible text. Use synthetic data for CI. The tracked results contain scores, timings and byte counts. No external upload step is configured.

Keep a separate interaction check for keyboard navigation, redaction, locale, widget readiness and correct named slots. Use the loading benchmark for API costs, time to actual data, concurrency and repeat navigation. Lighthouse's largest contentful paint can occur before a user can operate a widget.

The documented Vercel serve 14.2.4 loopback command also negotiated gzip for the real reference export. The response was 234,696 encoded bytes, and its 753,940 decoded bytes matched the CLI file byte for byte. Python’s standard static server is useful for the raw-file case.

## Production follow-up

Run the reference gate on a dedicated frontend CI runner, after the extension-enabled build. Keep the larger catalog as a separate capacity check with a visible result. Check staging's actual response encodings and record LCP, CLS and INP by route, device class, audience type and catalog size. Avoid recording URLs containing entity IDs or search terms. Investigate sustained field regressions independently of lab scores. [Core Web Vitals](https://web.dev/articles/vitals)

For field data, use the 75th percentile by device class. Starting targets are LCP ≤2.5 seconds, INP ≤200 milliseconds and CLS ≤0.1. In the same dashboard, track p95 time to first catalog facts and the working datetime control. Establish those application budgets with representative staging data and user expectations. [Web Vitals thresholds](https://web.dev/articles/vitals)
