// Sign in as two GitHub accounts and check what the portal asked GitHub. One line per check.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright');
const [portal, proxy, requests] = process.argv.slice(2);
const checks = [];
const check = (name, ok, seen) => {
  checks.push(ok);
  console.log(`${ok ? 'ok  ' : 'MISS'} ${name}${ok ? '' : `: ${JSON.stringify(seen)}`}`);
};
const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined;
const browser = await chromium.launch({ executablePath, proxy: { server: proxy, bypass: '127.0.0.1' } });
async function person(login) {
  const context = await browser.newContext({ ignoreHTTPSErrors: true });
  const page = await context.newPage();
  await page.goto(`${portal}/`);
  await page.locator('.portal-sign-in').click();
  await page.waitForURL((url) => url.host === 'github.com');
  await page.getByRole('button', { name: login }).click();
  await page.waitForURL((url) => url.origin === portal);
  await page.waitForLoadState();
  return page;
}
const alice = await person('alice-gh');
const me = await alice.evaluate(async () => (await fetch('/v1/me')).json());
check('the account with the id in the catalog signs in as that person', me.user === 'user:alice', me);
const stranger = await person('stranger');
const text = await stranger.locator('body').innerText();
check('an account the catalog does not name gets no session', text.includes('No portal account'), text);
await browser.close();

const sent = JSON.parse(readFileSync(requests, 'utf8'));
const paths = [...new Set(sent.filter((r) => r.agent === 'seikika').map((r) => `${r.method} https://${r.host}${r.path}`))];
check("the server called GitHub's two documented addresses and no other", JSON.stringify(paths) === JSON.stringify([
  'POST https://github.com/login/oauth/access_token', 'GET https://api.github.com/user']), paths);
// https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps
const authorize = Object.keys(sent.find((r) => r.path === '/login/oauth/authorize')?.query ?? {});
const documented = ['client_id', 'redirect_uri', 'login', 'scope', 'state', 'code_challenge', 'code_challenge_method', 'allow_signup', 'prompt'];
const extra = authorize.filter((name) => !documented.includes(name) && name !== 'response_type');
check('the browser took only parameters GitHub documents, and response_type', extra.length === 0, authorize);
const exchange = sent.find((r) => r.path === '/login/oauth/access_token');
const required = ['client_id', 'client_secret', 'code', 'code_verifier', 'redirect_uri'];
check('the exchange carries every documented field', required.every((name) => exchange.form.includes(name))
  && exchange.accept === 'application/json', exchange);
process.exit(checks.every(Boolean) ? 0 : 1);
