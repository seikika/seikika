import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { openingTitle, rememberedPortal, rememberPortal } = await vite.ssrLoadModule("/npm/ui/src/opening.ts");

test("an address names its page before any data arrives", () => {
  for (const [hash, title] of [
    ["", "Home"], ["#overview", "Home"], ["#entity/component%3Adefault%2Fcheckout", "checkout"], ["#entity/group%3Aacme%2Fpayments?tab=x", "acme/payments"],
    ["#catalog/Service", "Service"], ["#catalog", "Catalog"], ["#search?q=refund+api", "Search for “refund api”"], ["#search", "Search"],
    ["#standard-decisions?entity=x", "Standard decisions"], ["#some-page", "Some page"], ["#entity/%E0%A4%A", "Your page"],
  ]) assert.equal(openingTitle(hash), title, hash);
});

test("the portal's name lasts where the browser keeps it, and nothing breaks where it does not", t => {
  assert.equal(rememberedPortal(), undefined);
  rememberPortal("Acme");
  const kept = new Map();
  globalThis.localStorage = { getItem: key => kept.get(key) ?? null, setItem: (key, value) => kept.set(key, value) };
  t.after(() => { delete globalThis.localStorage; });
  rememberPortal("Acme");
  assert.equal(rememberedPortal(), "Acme");
  rememberPortal("");
  assert.equal(rememberedPortal(), "Acme");
});
