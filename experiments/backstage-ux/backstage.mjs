// How to reach each page, state and task in the generated Backstage app. See capture.mjs.
export const base = process.env.BACKSTAGE_URL ?? "http://localhost:7007";
export async function enter(page) {
  await page.goto(base);
  await page.getByRole("button", { name: "Enter" }).click();
  await page.waitForTimeout(2000);
}
export const pages = {
  landing: "/", home: "/home", search: "/search?query=payment", component: "/catalog/default/component/payments-api",
  team: "/catalog/default/group/payments", api: "/catalog/default/api/refunds/definition",
  docs: "/docs/default/component/order-placement/on-call/", create: "/create/templates/default/create-service",
  broken: "/catalog/default/component/legacy-importer", notifications: "/notifications", settings: "/settings",
};
const slow = (page) => page.route("**/api/catalog/**", async (route) => { await new Promise((r) => setTimeout(r, 9000)); await route.continue().catch(() => {}); });
export const states = {
  "empty-search": (page) => page.goto(base + "/search?query=zeppelin"),
  "missing-entity": (page) => page.goto(base + "/catalog/default/component/nope"),
  loading: async (page) => { await slow(page); await page.goto(base + "/catalog/default/component/payments-api"); },
  "server-down": async (page) => { await page.goto(base + "/"); await page.waitForTimeout(2500); await page.route("**/api/**", (route) => route.abort()); await page.getByRole("link", { name: "Payments API" }).first().click(); await page.waitForTimeout(2500); },
  "signed-out": async (page) => { await page.evaluate(() => localStorage.clear()); await page.goto(base); },
};
const side = (page, name) => page.locator("nav").getByText(name, { exact: true }).first();
async function find({ page, click, type }, text, result) {
  await click("Search", side(page, "Search"));
  await type("search", page.getByRole("dialog").getByRole("textbox"), text);
  await click(`the result ${result}`, page.getByRole("dialog").getByRole("link", { name: result }).first());
}
// "payments-api" finds nothing here, so each task uses a word that works. The first result named
// Payments API may be the API; the component is the second, with "Takes card" on both.
async function openPayments(h) {
  await h.click("Search", side(h.page, "Search"));
  await h.type("search", h.page.getByRole("dialog").getByRole("textbox"), "payments");
  await h.click("the result Payments API (component)", h.page.getByRole("dialog").locator('a[href="/catalog/default/component/payments-api"]').first());
}
export const tasks = {
  D1: openPayments,
  D2: async (h) => { await openPayments(h); return h.page.getByRole("link", { name: "Runbook" }).isVisible(); },
  D3: async (h) => { await openPayments(h); await h.page.getByText("Relations").first().scrollIntoViewIfNeeded(); await h.settle(); return h.page.getByText("Order placement").first().isVisible(); },
  D4: async (h) => {
    await h.click("APIs", side(h.page, "APIs"));
    await h.click("Refunds API", h.page.getByRole("link", { name: "Refunds API" }).first());
    await h.click("POST /refunds", h.page.getByText("Create a refund"));
    return h.page.getByText("It was created.").isVisible(); // settled: each step waits until the page stops changing
  },
  D5: async (h) => {
    await h.click("Search", side(h.page, "Search"));
    await h.type("search", h.page.getByRole("dialog").getByRole("textbox"), "queue keeps growing");
    await h.click("the result for order placement", h.page.getByRole("dialog").locator('a[href*="/order-placement/on-call"]').first());
    return h.page.getByText("deploy scale order-placement").isVisible(); // settled: each step waits until the page stops changing
  },
  D6: async (h) => {
    await h.click("Create", side(h.page, "Create"));
    await h.click("Choose", h.page.locator(".MuiCard-root").filter({ hasNotText: "Node.js service" }).getByRole("button", { name: "Choose" }));
    await h.type("Service name", h.page.getByLabel(/Service name/), "Gift Cards");
    await h.type("Description", h.page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.click("Owning team", h.page.getByLabel(/Owning team/));
    await h.click("Checkout", h.page.getByRole("option", { name: "Checkout" }));
    await h.click("Review", h.page.getByRole("button", { name: "Review" }));
    await h.page.screenshot({ path: process.argv[3] + "/task-D6-mistake.jpg", type: "jpeg", quality: 82 });
    await h.type("Service name", h.page.getByLabel(/Service name/), "gift-cards");
    await h.click("Review", h.page.getByRole("button", { name: "Review" }));
    await h.page.screenshot({ path: process.argv[3] + "/task-D6-review.jpg", type: "jpeg", quality: 82 });
    await h.click("Create", h.page.getByRole("button", { name: "Create", exact: true }));
    await h.page.waitForTimeout(3000);
  },
  // The template of #950's example, which the README registers beside the first one.
  D7: async (h) => {
    const { page } = h, next = (name) => page.getByRole("button", { name, exact: true });
    await h.click("Create", side(page, "Create"));
    await h.click("Choose on Node.js service", page.locator("article, .MuiCard-root").filter({ hasText: "Create a Node.js service" }).last().getByRole("button", { name: /choose/i }).last());
    await h.type("Service name", page.getByLabel(/Service name/), "gift-cards");
    await h.type("Description", page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.click("Owner", page.getByLabel(/^Owner/));
    await h.click("Checkout", page.getByRole("option", { name: "Checkout" }));
    await h.click("Database", page.getByLabel(/Database/));
    await h.click("PostgreSQL", page.getByRole("option", { name: "PostgreSQL" }));
    for (const [i, table] of ["cards", "payments"].entries()) {
      await h.click("Add item", page.getByRole("button", { name: /add/i }).last());
      await h.type(`table ${i + 1}`, page.locator('input[type="text"]').last(), table);
    }
    await h.page.screenshot({ path: process.argv[3] + "/task-D7-form.jpg", type: "jpeg", quality: 82, fullPage: true });
    await h.click("Next", next("Next"));
    await h.type("Repository", page.getByLabel(/^Repository/).last(), "gift-cards");
    await h.key("Tab");
    await h.click("Review", next("Review"));
    return page.getByText("Sells and checks gift cards.").isVisible(); // settled: h.click waits until the page is quiet
  },
  L1: async (h) => { await find(h, "payments team", /^Payments$/); await h.page.getByText("Ownership", { exact: true }).scrollIntoViewIfNeeded(); },
  L2: async (h) => { await find(h, "payments team", /^Payments$/); await h.page.getByText(/Payments members/).scrollIntoViewIfNeeded(); return h.page.getByText("Marek Nowak").first().isVisible(); },
  L3: async (h) => { return h.page.getByText("experimental").first().isVisible() && await h.page.getByText("deprecated").first().isVisible(); },
  O1: async (h) => { await find(h, "legacy", /Legacy importer/); return h.page.getByText(/Entities not found are/).isVisible(); },
  O2: async (h) => { await openPayments(h); return "no time or status is shown; only a refresh button"; },
  O3: async (h) => { await h.click("Settings", side(h.page, "Settings")); await h.click("Dark", h.page.getByRole("button", { name: /dark/i }).first()); return h.page.getByText("Ada Okafor").first().isVisible(); },
};
