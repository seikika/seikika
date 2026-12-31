import { words } from "@seikika/ui/entity";

const KEY = "seikika.portal";
/** The name this portal had when this browser last read it. The server tells it to nobody who is signed out. */
export function rememberedPortal(): string | undefined {
  try { return localStorage.getItem(KEY)?.slice(0, 100) || undefined; } catch { return undefined; }
}
export function rememberPortal(name: string) {
  try { if (name) localStorage.setItem(KEY, name); } catch { /* The next visit starts without a name. */ }
}

const PAGES: Record<string, string> = {
  "": "Home", overview: "Home", catalog: "Catalog", docs: "Documentation", actions: "Create and request", action: "Create and request", notifications: "Notifications",
  search: "Search", operations: "Operations", "audit-log": "Audit log", scorecards: "Scorecards", "tech-radar": "Tech radar", "github-actions": "GitHub Actions", "standard-decisions": "Standard decisions",
};

/** The page an address opens, in words that need no data: what a reader sees while the data is on its way. */
export function openingTitle(hash: string): string {
  const [path, params] = hash.replace(/^#/, "").split("?", 2);
  const [page, ...rest] = path.split("/");
  let id = rest.join("/");
  try { id = decodeURIComponent(id); } catch { return PAGES[page] ?? "Your page"; }
  if (page === "entity" && id) return id.slice(id.indexOf(":") + 1).replace(/^default\//, "");
  if (page === "catalog" && id) return id;
  if (page === "search") {
    const term = new URLSearchParams(params).get("q")?.trim();
    if (term) return "Search for “" + term + "”";
  }
  const name = PAGES[page] ?? words(page);
  return name.charAt(0).toUpperCase() + name.slice(1);
}
