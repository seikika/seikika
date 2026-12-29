// How to reach each page, state and task in the Seikika portal. See capture.mjs.
// SEIKIKA_AFTER=1 follows the portal as it is after this review's changes.
const after = Boolean(process.env.SEIKIKA_AFTER);
export const base = process.env.SEIKIKA_URL ?? "http://127.0.0.1:8080";
const signedOut = process.env.SEIKIKA_SIGNED_OUT_URL ?? "http://127.0.0.1:8081";
// Where a screen reader starts: Orca opens the address itself.
export const reader = "/?as=ada@acme.example";
export async function enter(page) { await page.goto(base + "/?as=ada@acme.example"); await page.waitForTimeout(800); }
const at = (hash) => "/?as=ada@acme.example" + hash;
const entity = (id) => at("#entity/" + encodeURIComponent(id));
export const pages = {
  landing: at(""), catalog: at("#catalog"), components: at("#catalog/Component"), search: at("#search?q=payment"),
  component: entity("component:default/payments-api"), team: entity("group:default/payments"),
  api: at("#docs?entity=api:default/refunds"), docs: at("#docs?entity=component:default/order-placement&page=on-call.md"),
  create: at("#actions"), broken: entity("component:default/legacy-importer"), notifications: at("#notifications"),
  operations: (page) => page.goto(base + "/?as=grace@acme.example#operations"),
  // The landing page of somebody who approves requests, and administers the portal.
  "landing-approver": (page) => page.goto(base + "/?as=grace@acme.example"),
};
export const states = {
  "empty-search": (page) => page.goto(base + at("#search?q=zeppelin")),
  "missing-entity": (page) => page.goto(base + entity("component:default/nope")),
  loading: async (page) => { await page.route("**/v1/**", async (route) => { await new Promise((r) => setTimeout(r, 9000)); await route.continue().catch(() => {}); }); await page.goto("about:blank"); await page.goto(base + entity("component:default/payments-api")); },
  "server-down": async (page) => { await page.goto(base + at("")); await page.waitForTimeout(1500); await page.route("**/v1/**", (route) => route.abort()); await page.evaluate(() => { location.hash = "entity/component:default%2Fpayments-api"; }); await page.waitForTimeout(2000); },
  "signed-out": (page) => page.goto(signedOut + "/"),
  "not-allowed": (page) => page.goto(base + at("#operations")),
};
const box = (page) => page.getByRole("search").getByRole("searchbox").or(page.getByRole("search").getByRole("combobox")).first();
async function find({ page, click, type, key }, text, id, title) {
  await type("search", box(page), text);
  if (after) {
    await click(`the suggestion ${title}`, page.getByRole("option", { name: title }).first());
    return;
  }
  await key("Enter");
  await click(`the result ${id}`, page.getByRole("link", { name: id, exact: true }).first());
}
const openPayments = (h) => find(h, "payments-api", "component:default/payments-api", /^Payments API.*Component/);
const main = (page) => page.locator("main");
export const tasks = {
  D1: (h) => find(h, "payment", "component:default/payments-api", /^Payments API.*Component/),
  D2: async (h) => { await openPayments(h); return (await main(h.page).getByRole("link", { name: "Runbook" }).count()) > 0 || "the runbook, dashboard and source links are not shown"; },
  D3: async (h) => { await openPayments(h); return main(h.page).getByRole("link", { name: "Order placement", exact: true }).last().isVisible(); },
  D4: async (h) => {
    await h.type("search", box(h.page), "refund");
    if (after) await h.click("the suggestion POST /refunds, Create a refund", h.page.getByRole("option", { name: /Create a refund/ }).first());
    else { await h.key("Enter"); await h.click("the result Create a refund", h.page.getByRole("link", { name: /POST \/refunds/ }).first()); }
    return h.page.getByText("It was created.").first().isVisible(); // settled: each step waits until the page stops changing
  },
  D5: async (h) => {
    await h.type("search", box(h.page), "queue keeps growing");
    if (after) await h.click("the suggestion for Order placement", h.page.getByRole("option", { name: /Order placement/ }).first());
    else { await h.key("Enter"); await h.click("the result for Order placement", h.page.locator("main li, main tr, main article").filter({ hasText: /Order placement|order-placement/ }).getByRole("link").first()); }
    return h.page.getByText("deploy scale order-placement").first().isVisible(); // settled: each step waits until the page stops changing
  },
  D6: async (h) => {
    await h.click(after ? "Create and request" : "Actions", h.page.getByRole("tab", { name: after ? /^Create and request/ : /^Actions/ }));
    if (after) await h.click("Create service", main(h.page).getByRole("link", { name: "Create service" }));
    await h.type("Service name", h.page.getByLabel(/^Service name/), "Gift Cards");
    await h.type("Description", h.page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.choose("Owning team", h.page.getByLabel(/^Owning team/), "checkout");
    await h.click("Preview", h.page.getByRole("button", { name: /Preview/ }));
    await h.page.screenshot({ path: process.argv[3] + "/task-D6-mistake.jpg", type: "jpeg", quality: 82 });
    await h.type("Service name", h.page.getByLabel(/^Service name/), "gift-" + Date.now() % 100000);
    await h.click("Preview", h.page.getByRole("button", { name: /Preview/ }));
    await h.page.screenshot({ path: process.argv[3] + "/task-D6-review.jpg", type: "jpeg", quality: 82 });
    await h.click("Submit", h.page.getByRole("button", { name: /Submit|Confirm/ }).first());
  },
  // The template of #950's example, which `seikika template import` added to the portal.
  D7: async (h) => {
    const { page } = h;
    await h.click("Create and request", page.getByRole("tab", { name: /^Create and request/ }));
    await h.click("Node service", main(page).getByRole("link", { name: "Node service" }));
    await h.type("Service name", page.getByLabel(/^Service name/), "gift-cards");
    await h.type("Description", page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.type("Owner", page.getByLabel(/^Owner/), "Checkout");
    // The browser draws these suggestions itself, so this script fills in what choosing one does.
    await h.click("the suggestion Checkout", page.getByLabel(/^Owner/));
    await page.getByLabel(/^Owner/).fill("group:default/checkout");
    await h.choose("Database", page.getByLabel(/^Database/), "PostgreSQL");
    await h.type("Tables", page.getByLabel(/^Tables/), "cards\npayments");
    await h.type("Repository", page.getByLabel(/^Repository/), "gift-cards");
    await page.screenshot({ path: process.argv[3] + "/task-D7-form.jpg", type: "jpeg", quality: 82, fullPage: true });
    await h.click("Preview", page.getByRole("button", { name: /Preview/ }));
    return main(page).getByText("Create the private repository acme/gift-cards").first().isVisible(); // settled: h.click waits until the page is quiet
  },
  L1: async (h) => {
    if (after) { await h.click("Payments", main(h.page).getByRole("link", { name: "Payments", exact: true }).first()); return true; }
    await main(h.page).getByText(/owned (entities|items)/).first().scrollIntoViewIfNeeded(); return main(h.page).getByText(/17 owned (entities|items)/).isVisible(); // settled: each step waits until the page stops changing
  },
  L2: async (h) => {
    if (after) await h.click("Payments", main(h.page).getByRole("link", { name: "Payments", exact: true }).first());
    else await h.click("group:default/payments", main(h.page).getByRole("link", { name: "group:default/payments" }).first());
    const person = main(h.page).getByText("Marek Nowak").first();
    await person.scrollIntoViewIfNeeded(); return person.isVisible(); // settled: each step waits until the page stops changing
  },
  L3: async (h) => {
    const seen = async () => await main(h.page).getByText("experimental").first().isVisible() && await main(h.page).getByText("deprecated").first().isVisible();
    if (after) return seen();
    await h.click("Component", h.page.getByRole("navigation").getByRole("link", { name: /^Component/ }).first());
    await h.click("Grid", h.page.getByRole("button", { name: "Grid" }).or(h.page.getByRole("radio", { name: "Grid" })).or(h.page.getByText("Grid", { exact: true })).first());
    return await seen() || "the list does not show lifecycle until a filter or a column is added";
  },
  O1: async (h) => { await find(h, "legacy", "component:default/legacy-importer", /Legacy importer/); return (await main(h.page).getByText(/not in the catalog/).count()) > 0 || "nothing says that the owner or the dependency is missing"; },
  O2: async (h) => { await openPayments(h); if (after) return main(h.page).getByText(/Read .*ago|Checked .*ago|Updated .*ago/).first().isVisible(); await h.click("Connector freshness", h.page.getByText("Connector freshness and action access")); },
  O3: async (h) => {
    if (!after) return "there is no theme control; the portal follows the system";
    await h.click("the account menu", h.page.getByRole("button", { name: /Ada Okafor/ }));
    await h.click("Dark", h.page.getByRole("radio", { name: "Dark" }).or(h.page.getByRole("button", { name: "Dark" })).first());
    return h.page.getByText("Ada Okafor").first().isVisible(); // settled: each step waits until the page stops changing
  },
};
