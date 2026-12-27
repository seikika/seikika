// Seikika by keyboard, by touch and by ear. See ways.mjs. Suggestions appear below the search box.
const main = (h) => h.page.locator("main");
const sees = (h, text) => main(h).getByText(text).first().isVisible();
const search = async (h, text, result) => {
  await h.tabTo(/^Skip to search$/); await h.key("Enter"); await h.type(text);
  for (let i = 0; i < 12; i++) {
    await h.key("ArrowDown");
    if (result.test(h.at().name)) { await h.key("Enter"); return; }
  }
  throw new Error(`no suggestion ${result}`);
};
export const keyboard = {
  D1: (h) => search(h, "payment", /^Payments API.*Component/),
  D2: async (h) => { await search(h, "payments", /^Payments API.*Component/); return sees(h, "Runbook"); },
  D4: async (h) => { await search(h, "refund", /Create a refund/); return sees(h, "It was created."); },
  D6: async (h) => {
    await h.tabTo(/^Home$/); await h.key("ArrowDown", 2); await h.key("Enter"); await h.tabTo(/^Create service$/); await h.key("Enter");
    await h.tabTo(/^Service name/); await h.type("Gift Cards");
    await h.key("Tab"); await h.type("Sells and checks gift cards.");
    await h.key("Tab"); await h.type("checkout");
    await h.tabTo(/Preview/); await h.key("Enter");
    if (!/^Service name/.test(h.at().name)) await h.tabTo(/^Service name/, { key: "Shift+Tab" });
    await h.key("Control+a"); await h.type("gift-" + Date.now() % 100000);
    await h.tabTo(/Preview/); await h.key("Enter");
    await h.tabTo(/Submit|Confirm/); await h.key("Enter");
    return sees(h, /must approve|approve|Waiting/i);
  },
  L1: async (h) => { await h.tabTo(/^Skip to content$/); await h.key("Enter"); await h.tabTo(/^Payments$/, { href: "group" }); await h.key("Enter"); return sees(h, /owns|Owned/i); },
  O1: async (h) => { await search(h, "legacy", /Legacy importer/); return sees(h, /not in the catalog/); },
};

const box = (h) => h.page.getByRole("search").getByRole("combobox").first();
const find = async (h, text, result) => {
  await h.type("search", box(h), text);
  await h.tap("the suggestion", h.page.getByRole("option", { name: result }).first());
};
export const phone = {
  D1: (h) => find(h, "payment", /^Payments API.*Component/),
  D2: async (h) => {
    await find(h, "payments", /^Payments API.*Component/);
    await h.read("the owner and lifecycle", main(h).getByText("Lifecycle").first());
    return h.read("the runbook", main(h).getByRole("link", { name: "Runbook" }).first());
  },
  D5: async (h) => { await find(h, "queue keeps growing", /Order placement/); return h.read("the command", h.page.getByText("deploy scale order-placement").first()); },
  D6: async (h) => {
    await h.tap("All sections", h.page.getByRole("button", { name: /All sections/ }));
    await h.tap("Create and request", h.page.getByRole("tab", { name: /^Create and request/ }));
    await h.tap("Create service", main(h).getByRole("link", { name: "Create service" }));
    await h.type("Service name", h.page.getByLabel(/^Service name/), "Gift Cards");
    await h.type("Description", h.page.getByLabel(/^Description/), "Sells and checks gift cards.");
    await h.choose("Owning team", h.page.getByLabel(/^Owning team/), "checkout");
    await h.tap("Preview", h.page.getByRole("button", { name: /Preview/ }));
    await h.type("Service name", h.page.getByLabel(/^Service name/), "gift-" + Date.now() % 100000);
    await h.tap("Preview", h.page.getByRole("button", { name: /Preview/ }));
    await h.tap("Submit", h.page.getByRole("button", { name: /Submit|Confirm/ }).first());
    await h.page.waitForTimeout(3000);
  },
  L1: async (h) => { await h.tap("Payments", main(h).getByRole("link", { name: "Payments", exact: true }).first()); return h.read("what the team owns", main(h).getByText(/owns|Owned/i).first()); },
  O1: async (h) => { await find(h, "legacy", /Legacy importer/); return h.read("what is wrong", main(h).getByText(/not in the catalog/).first()); },
};

// By ear: a reader presses the key for the next button, link, heading or field, and stops at words they know.
const hear = async (h, text, result) => {
  await h.key("ctrl+Home"); await h.until("Tab", /skip to search/i); await h.key("Enter"); await h.wait(800);
  await h.type(text); await h.wait(1500);
  await h.until("Down", result, 14); await h.key("Enter"); await h.wait(3000);
};
const after = (h, words) => words.test(h.said()) || "never said";
export const reader = {
  D1: async (h) => { await hear(h, "payment", /Payments API Component/); await h.key("Tab"); return after(h, /Payments API/); },
  D2: async (h) => { await hear(h, "payments", /Payments API Component/); await h.until("Down", /lifecycle/i, 60); await h.until("Down", /runbook/i, 40); return after(h, /runbook/i); },
  D4: async (h) => { await hear(h, "refund", /Create a refund/); await h.until("Down", /It was created|201/i, 90); },
  D6: async (h) => {
    await h.key("ctrl+Home"); await h.until("Tab", /^Home|Home page tab/i); await h.key("Down", 2); await h.key("Enter"); await h.wait(2000);
    await h.until("Tab", /Create service link/i); await h.key("Enter"); await h.wait(1500);
    await h.until("Tab", /Service name/i); await h.type("Gift Cards");
    await h.key("Tab"); await h.type("Sells and checks gift cards.");
    await h.key("Tab"); await h.type("checkout");
    await h.until("Tab", /preview/i); await h.key("Enter"); await h.wait(1500);
    if (!/Service name/i.test(h.said())) await h.until("shift+Tab", /Service name/i);
    await h.key("ctrl+a"); await h.type("gift-" + Date.now() % 100000);
    await h.until("Tab", /preview/i); await h.key("Enter"); await h.wait(2500);
    await h.until("Down", /Submit for approval/i, 60); await h.key("Enter"); await h.wait(3000);
    return after(h, /Waiting for approval/i);
  },
  L2: async (h) => { await h.key("ctrl+Home"); await h.until("k", /Payments link/i, 60); await h.key("Enter"); await h.wait(2500); await h.until("Down", /Part of|Parent/i, 60); await h.key("Down", 2); await h.until("Down", /Marek/i, 90); },
  O1: async (h) => { await hear(h, "legacy", /Legacy importer/); await h.until("Down", /not in the catalog/i, 60); await h.key("Down", 3); },
};
