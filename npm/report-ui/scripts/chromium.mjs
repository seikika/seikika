// Launch Chromium for the report-ui scripts, in CI, on a workstation and in a cloud session.
//
// PLAYWRIGHT_CHROMIUM_EXECUTABLE, when set, names the binary. Otherwise Playwright's own build is
// used. When that build is not installed, which is the case in a Claude Code cloud session where
// /opt/pw-browsers holds a different build than this Playwright expects, the preinstalled one is
// used instead, with a note on stderr; with neither, the error says how to fix it.
import { existsSync } from 'node:fs';
import { chromium } from 'playwright';

export const PREINSTALLED = '/opt/pw-browsers/chromium';
export const INSTALL = 'pnpm --filter @seikika/astro-report exec playwright install chromium';

export async function launchChromium(options = {}, { browserType = chromium, preinstalled = PREINSTALLED } = {}) {
  const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
  if (executablePath) return browserType.launch({ ...options, executablePath });
  try {
    return await browserType.launch(options);
  } catch (error) {
    if (!/Executable doesn't exist/.test(error.message)) throw error;
    if (existsSync(preinstalled)) {
      console.error(`Playwright's Chromium is not installed; using ${preinstalled}. `
        + 'Set PLAYWRIGHT_CHROMIUM_EXECUTABLE to choose another binary.');
      return browserType.launch({ ...options, executablePath: preinstalled });
    }
    error.message = `${error.message}\nRun \`${INSTALL}\`, or set PLAYWRIGHT_CHROMIUM_EXECUTABLE to a Chromium binary.`;
    throw error;
  }
}
