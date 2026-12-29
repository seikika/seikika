// What a person's browser does and must refuse to do. Prints one line per check; exits 1 on a miss.
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const [portal, issuer, shots] = process.argv.slice(2);
const checks = [];
const check = (name, ok, seen) => {
  checks.push(ok);
  console.log(`${ok ? "ok  " : "MISS"} ${name}${ok ? "" : `: ${JSON.stringify(seen)}`}`);
};
const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined;
const browser = await chromium.launch({ executablePath });

async function person(login) {
  const context = await browser.newContext({ ignoreHTTPSErrors: true, deviceScaleFactor: 2 });
  const page = await context.newPage();
  await page.goto(`${portal}/#entity/repository:payments-api`);
  await page.locator(".portal-sign-in").waitFor();
  if (login === "alice") await page.screenshot({ path: `${shots}/signed-out.png` });
  await page.locator(".portal-sign-in").click();
  await page.locator("input[name=login]").fill(login);
  await page.locator("input[name=password]").fill("any");
  await page.locator("button[type=submit]").click();
  await page.locator("button[type=submit]").click(); // consent
  await page.waitForURL((url) => url.origin === portal);
  return { context, page };
}
const me = (page) => page.evaluate(async () => {
  const response = await fetch("/v1/me");
  return { status: response.status, ...(await response.json()) };
});

/** Open the account menu, which says who is signed in and holds the way out. */
async function account(page, user) {
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByText("Signed in as " + user, { exact: true }).waitFor();
}

const { context, page } = await person("alice");
await account(page, "user:alice");
check("sign-in returns to the page it began on", page.url() === `${portal}/#entity/repository:payments-api`, page.url());
const seen = [];
for (let i = 0; i < 6; i++) seen.push((await me(page)).user);
check("both replicas know the session", seen.every((user) => user === "user:alice"), seen);
await page.screenshot({ path: `${shots}/signed-in.png` });

const cookies = Object.fromEntries((await context.cookies(portal)).map((c) => [c.name, c]));
const session = cookies["__Host-seikika-session"];
check("the session cookie is Secure, HttpOnly and Strict",
  session?.secure && session.httpOnly && session.sameSite === "Strict", session);
check("the flow cookie is gone", !cookies["__Host-seikika-signin"], cookies);
const readable = await page.evaluate(() => document.cookie);
check("scripts cannot read the session", !readable.includes("session"), readable);

const bare = await page.evaluate(async () => (await fetch("/auth/logout", { method: "POST" })).status);
check("a change without the CSRF token is refused", bare === 403, bare);

const other = await context.newPage();
await other.goto(`${issuer}/another-site`);
await other.getByRole("button", { name: "Forged sign-out" }).click();
await other.waitForLoadState();
check("another site cannot sign the browser out", (await me(page)).user === "user:alice", await me(page));
await other.goto(`${issuer}/another-site`);
await other.getByRole("link").click();
await account(other, "user:alice");
check("a link from another site opens signed in", true);

const [signOut] = await Promise.all([
  page.waitForResponse((r) => r.url().endsWith("/auth/logout")),
  page.getByRole("button", { name: "Sign out" }).click(),
]);
check("the portal's own button passes the CSRF check", signOut.status() < 400, signOut.status());
await page.waitForURL(`${portal}/auth/signed-out`);
await page.screenshot({ path: `${shots}/signed-out-page.png` });
check("signing out clears the cookies", (await context.cookies(portal)).every((c) => !c.name.includes("seikika")), await context.cookies(portal));
await other.locator(".portal-sign-in").waitFor({ timeout: 15_000 });
const left = await other.locator("body").innerText();
check("another tab shows nothing of someone who signed out", !left.includes("payments-api"), left);
await context.addCookies([session]);
const after = [(await me(other)).status, (await me(other)).status];
check("a copied cookie is dead on both replicas", after.every((status) => status === 401), after);

for (const [login, says] of [["bob", "could not be verified"], ["stranger", "No portal account"]]) {
  const { context: theirs, page: at } = await person(login);
  const text = await at.locator("body").innerText();
  check(`${login} gets no session (${says})`,
    text.includes(says) && !(await theirs.cookies(portal)).some((c) => c.name.includes("session")), text);
}
await browser.close();
process.exit(checks.every(Boolean) ? 0 : 1);
