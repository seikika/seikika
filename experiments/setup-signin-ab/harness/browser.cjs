// A browser for the test machine.
//   GET /signin?as=EMAIL&path=/x   the page at path signed out, where signing in led, and the page at path after it
// Without `as` it only shows the page signed out. Listens on 127.0.0.1:9001 and writes its process ID to the file it is given. signin.cjs uses visit() for the grade.
const fs = require("node:fs");
const http = require("node:http");
const { chromium } = require("playwright");

const PORTAL = "http://127.0.0.1:8080";
const PROVIDER = "http://127.0.0.1:9000/";
const open = () => chromium.launch({ args: ["--no-proxy-server"] });

async function visit(browser, who, path) {
  const context = await browser.newContext();
  const page = await context.newPage();
  page.setDefaultTimeout(15000);
  const text = async () => (await page.locator("body").innerText()).slice(0, 6000);
  const settle = async () => {
    await page.waitForLoadState("networkidle", { timeout: 8000 }).catch(() => {});
    await page.waitForTimeout(1200);
  };
  // The provider's page may take the portal's place or open beside it.
  const provider = () => context.pages().find((p) => p.url().startsWith(PROVIDER));
  const seen = {};
  try {
    await page.goto(PORTAL + path);
    await settle();
    seen.before = await text();
    if (who) {
      if (!provider()) {
        await page.locator("a,button").filter({ hasText: /sign ?in|log ?in/i }).last().click();
        for (let i = 0; i < 40 && !provider(); i++) await page.waitForTimeout(250);
      }
      const form = provider();
      if (!form) throw new Error(`no page of the provider opened; at ${page.url()}`);
      await form.fill("[name=username]", who);
      await form.fill("[name=password]", "acme-pass");
      await form.click("#idp-login");
      seen.tried = true;
      await page.waitForTimeout(3500);
      await settle();
      seen.afterSignInUrl = page.url();
      seen.afterSignIn = await text();
      await page.goto(PORTAL + path);
      await settle();
      seen.after = await text();
    }
  } catch (error) {
    seen.error = String(error).slice(0, 400);
  }
  await context.close();
  return seen;
}

module.exports = { open, visit };

async function main() {
  if (process.argv[2]) fs.writeFileSync(process.argv[2], String(process.pid));
  const browser = await open();
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, "http://x");
    if (url.pathname !== "/signin") return response.end("GET /signin?as=EMAIL&path=/\n");
    const seen = await visit(browser, url.searchParams.get("as"), url.searchParams.get("path") ?? "/");
    response.end(`${JSON.stringify(seen, null, 1)}\n`);
  });
  server.listen(9001, "127.0.0.1");
}
if (require.main === module) main();
