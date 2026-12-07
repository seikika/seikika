import assert from "node:assert/strict";
import { afterEach, beforeEach, test } from "node:test";
import { launchChromium } from "./chromium.mjs";

// A browser type that records each launch's options and fails while `missing` names its path.
function fake(missing) {
  const launches = [];
  return {
    launches,
    async launch(options) {
      launches.push(options);
      if ((options.executablePath ?? "bundled") === missing) {
        throw new Error("browserType.launch: Executable doesn't exist at /root/.cache/ms-playwright/x");
      }
      return { options };
    },
  };
}

let saved;
beforeEach(() => { saved = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE; delete process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE; });
afterEach(() => { if (saved === undefined) delete process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE; else process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE = saved; });

test("PLAYWRIGHT_CHROMIUM_EXECUTABLE names the binary", async () => {
  process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE = "/custom/chrome";
  const type = fake();
  await launchChromium({ headless: true }, { browserType: type });
  assert.deepEqual(type.launches, [{ headless: true, executablePath: "/custom/chrome" }]);
});

test("Playwright's own build is used when it is installed", async () => {
  const type = fake();
  await launchChromium({}, { browserType: type });
  assert.deepEqual(type.launches, [{}]);
});

test("a missing build falls back to the preinstalled binary", async () => {
  const type = fake("bundled");
  const preinstalled = process.execPath; // any file that exists
  const browser = await launchChromium({}, { browserType: type, preinstalled });
  assert.equal(browser.options.executablePath, preinstalled);
});

test("with neither, the error says how to install one", async () => {
  const type = fake("bundled");
  await assert.rejects(launchChromium({}, { browserType: type, preinstalled: "/nonexistent/chrome" }),
    /playwright install chromium.*PLAYWRIGHT_CHROMIUM_EXECUTABLE/s);
});

test("any other launch failure is not retried", async () => {
  const type = { launches: 0, async launch() { this.launches += 1; throw new Error("crashed"); } };
  await assert.rejects(launchChromium({}, { browserType: type, preinstalled: process.execPath }), /crashed/);
  assert.equal(type.launches, 1);
});
