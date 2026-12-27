// Backstage by keyboard, by touch and by ear. See ways.mjs. Its search box opens in a dialog that has the focus.
const search = async (h, text, result) => { await h.tabTo(/^Search$/); await h.key("Enter"); await h.type(text); await h.tabTo(result); await h.key("Enter"); };
const has = (h, text) => h.page.getByText(text).first().isVisible();
export const keyboard = {
  D1: (h) => search(h, "payment", /^Payments API/),
  D2: async (h) => { await search(h, "payments", /^Payments API/); return has(h, "Runbook"); },
  D4: async (h) => {
    await h.tabTo(/^APIs$/); await h.key("Enter");
    await h.tabTo(/^Refunds API$/); await h.key("Enter");
    await h.tabTo(/^Definition$/i); await h.key("Enter");
    await h.tabTo(/refunds/i); await h.key("Enter");
    return has(h, "It was created.");
  },
  D6: async (h) => {
    await h.tabTo(/^Create$/); await h.key("Enter");
    await h.tabTo(/^Choose$/); await h.key("Enter");
    await h.tabTo(/Service name/); await h.type("Gift Cards");
    await h.key("Tab"); await h.type("Sells and checks gift cards.");
    await h.key("Tab"); await h.type("Checkout"); await h.key("ArrowDown"); await h.key("Enter");
    await h.tabTo(/^Review$/); await h.key("Enter");
    await h.tabTo(/Service name/, { key: "Shift+Tab" }); await h.key("Control+a"); await h.type("gift-cards");
    await h.tabTo(/^Review$/); await h.key("Enter");
    await h.tabTo(/^Create$/); await h.key("Enter");
    await h.page.waitForTimeout(3000);
  },
  L1: async (h) => { await search(h, "payments team", /^Payments\b/); return has(h, "Ownership"); },
  O1: async (h) => { await search(h, "legacy", /Legacy importer/); return has(h, /Entities not found are/); },
};
const menu = (h) => h.page.getByRole("button", { name: /menu|navigation/i }).first();
void menu;
export const phone = {};
export const reader = {};
