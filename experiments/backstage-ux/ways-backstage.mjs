// Backstage by keyboard, by touch and by ear. See ways.mjs. Search opens a dialog that has the focus.
// In D4 the heading that Orca reaches with b has no keyboard focus, so Enter does nothing until Tab and Shift+Tab put it there.
const page = (kind, name) => `/catalog/default/${kind}/${name}`;
const search = async (h, text, result, href) => {
  await h.tabTo(/^Search$/); await h.key("Enter"); await h.type(text);
  await h.tabTo(result, { href }); await h.key("Enter");
};
const sees = (h, text) => h.page.getByText(text).first().isVisible();
export const keyboard = {
  D1: (h) => search(h, "payment", /^Payments API/, page("component", "payments-api")),
  D2: async (h) => { await search(h, "payments", /^Payments API/, page("component", "payments-api")); return sees(h, "Runbook"); },
  D4: async (h) => {
    await search(h, "refunds", /^Refunds API/, page("api", "refunds"));
    await h.tabTo(/POST .*Create a refund/); await h.key("Enter");
    return sees(h, "It was created.");
  },
  D6: async (h) => {
    await h.tabTo(/^Create$/); await h.key("Enter");
    await h.tabTo(/^Choose$/i); await h.key("Enter");
    await h.tabTo(/Service name/); await h.type("Gift Cards");
    await h.key("Tab"); await h.type("Sells and checks gift cards.");
    await h.key("Tab"); await h.type("Checkout"); await h.key("ArrowDown"); await h.key("Enter");
    await h.tabTo(/^Review$/i); await h.key("Enter");
    await h.tabTo(/Service name/, { key: "Shift+Tab" }); await h.key("Control+a"); await h.type("gift-cards");
    await h.tabTo(/^Review$/i); await h.key("Enter");
    await h.tabTo(/^Create$/); await h.key("Enter");
    await h.page.waitForTimeout(3000);
    return sees(h, /Finish/);
  },
  L1: async (h) => { await search(h, "payments team", /^Payments/, page("group", "payments")); return sees(h, "Ownership"); },
  O1: async (h) => { await search(h, "legacy", /Legacy importer/); return sees(h, /Entities not found are/); },
};

const find = async (h, text, href) => {
  await h.tap("Search in the bar at the bottom", h.page.locator("a.MuiBottomNavigationAction-root").first());
  await h.type("search", h.page.getByRole("textbox").first(), text);
  await h.tap("the result", h.page.locator("li, article").locator(`a[href*="${href}"]`).first());
};
export const phone = {
  D1: (h) => find(h, "payment", page("component", "payments-api")),
  D2: async (h) => {
    await find(h, "payments", page("component", "payments-api"));
    await h.read("the owner and lifecycle", h.page.getByText("Lifecycle", { exact: true }).first());
    return h.read("the runbook", h.page.getByText("Runbook").first());
  },
  D5: async (h) => { await find(h, "queue keeps growing", "/order-placement/on-call"); return h.read("the command", h.page.getByText("deploy scale order-placement").first()); },
  D6: async (h) => {
    await h.tap("Create", h.page.getByRole("link", { name: "Create" }).first());
    const card = h.page.locator("article, .MuiCard-root").filter({ hasText: "Create a service repository" }).last();
    await h.tap("Choose", card.getByRole("button", { name: /choose/i }));
    await h.type("Service name", h.page.getByLabel(/Service name/), "Gift Cards");
    await h.type("Description", h.page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.tap("Owning team", h.page.getByLabel(/Owning team/));
    await h.tap("Checkout", h.page.getByRole("option", { name: "Checkout" }));
    await h.tap("Review", h.page.getByRole("button", { name: "Review" }));
    await h.type("Service name", h.page.getByLabel(/Service name/), "gift-cards");
    await h.tap("Review", h.page.getByRole("button", { name: "Review" }));
    await h.tap("Create", h.page.getByRole("button", { name: "Create", exact: true }));
    await h.page.waitForTimeout(3000);
  },
  L1: async (h) => { await find(h, "payments team", page("group", "payments")); return h.read("what the team owns", h.page.getByText("Ownership", { exact: true }).first()); },
  O1: async (h) => { await find(h, "legacy", page("component", "legacy-importer")); return h.read("what is wrong", h.page.getByText(/Entities not found are/).first()); },
};

// By ear: a reader presses the key for the next button, link, heading or field, and stops at words they know.
const hear = async (h, text, result, href) => {
  await h.key("ctrl+Home"); await h.until("b", /search/i); await h.key("Enter"); await h.wait(1500);
  await h.type(text); await h.wait(2000);
  await h.until("Tab", result, 60, href); await h.key("Enter"); await h.wait(4000);
};
const after = (h, words) => words.test(h.said()) || "never said";
export const reader = {
  D1: async (h) => { await hear(h, "payment", /Payments API/, page("component", "payments-api")); await h.key("ctrl+Home"); await h.until("h", /Payments API/); },
  D2: async (h) => { await hear(h, "payments", /Payments API/, page("component", "payments-api")); await h.key("ctrl+Home"); await h.until("Down", /lifecycle/i, 90); await h.until("Down", /runbook/i, 60); return after(h, /runbook/i); },
  D4: async (h) => { await hear(h, "refunds", /Refunds API/); await h.key("ctrl+Home"); await h.until("b", /Create a refund/i); await h.key("Tab"); await h.key("shift+Tab"); await h.key("Enter"); await h.wait(2500); return /It was created/.test(h.said()); },
  D6: async (h) => {
    await h.key("ctrl+Home"); await h.until("k", /^Create|Create link/i); await h.key("Enter"); await h.wait(3000);
    await h.until("b", /choose/i); await h.key("Enter"); await h.wait(3000);
    await h.until("e", /Service name/i); await h.key("Orca+a"); await h.type("Gift Cards");
    await h.key("Tab"); await h.type("Sells and checks gift cards.");
    await h.key("Tab"); await h.type("Checkout"); await h.wait(500); await h.key("Down"); await h.key("Enter");
    await h.until("Tab", /review/i); await h.key("Enter"); await h.wait(1500);
    await h.key("shift+Tab"); await h.until("shift+Tab", /Service name/i);
    await h.key("ctrl+a"); await h.type("gift-cards");
    await h.until("Tab", /review/i); await h.key("Enter"); await h.wait(2500);
    await h.until("Tab", /^Create push button|Create push button/i, 60); await h.key("Enter"); await h.wait(6000);
    await h.key("ctrl+Home"); await h.until("Down", /finish|completed|error|succe/i, 60);
  },
  L2: async (h) => { await hear(h, "payments team", /Payments link/, page("group", "payments")); await h.key("ctrl+Home"); await h.until("Down", /Parent Group/i, 60); await h.key("Down", 2); await h.until("Down", /Marek/i, 90); },
  O1: async (h) => { await hear(h, "legacy", /Legacy importer/); await h.key("ctrl+Home"); await h.until("Down", /not found/i, 60); await h.key("Down", 3); },
};
