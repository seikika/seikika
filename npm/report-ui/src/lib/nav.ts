/**
 * Where a report route lives in the browser's address bar.
 *
 * A route is the report's own address without a leading `#`, such as `catalog/Crate` or
 * `scorecards?role=meta`. In hash mode, the default, it is the URL fragment, so a single HTML file
 * works offline and on any host. In path mode it is a real path under `base`, such as
 * `/report/catalog/Crate/`, for hosts that serve a page at every route (D01M8X6TNQA34YD06YRCKPH2WYX).
 */
import { trimSlashes } from "./slashes.mjs";

export type RoutingMode = "hash" | "path";

export interface Routing {
  mode: RoutingMode;
  /** The path the report is served from in path mode, such as `/report`. */
  base?: string;
}

// The first segment of every report route, so an in-page anchor such as `#top` is not read as one.
const ROUTE = /^#(?:overview|meta|catalog|entity|tracks?|campaigns?|scorecards?|rule|compare|assessments?|rubrics?|actions?)(?:[/?]|$)/;

let mode: RoutingMode = "hash";
let base = "";

/** Choose hash or path URLs for this page. Call it once, before the report renders. */
export function configureRouting(routing: Routing | undefined): void {
  mode = routing?.mode === "path" ? "path" : "hash";
  base = trimSlashes(routing?.base ?? "");
}

export function routingMode(): RoutingMode {
  return mode;
}

// Ids keep their natural `:` and `/` in path mode, so `/report/entity/crate:seikika-cli/` reads as written.
// A rule route keeps its scorecard segment encoded: the first slash after `rule/` ends that segment.
function readable(route: string): string {
  const query = route.indexOf("?");
  let path = query < 0 ? route : route.slice(0, query);
  const tail = query < 0 ? "" : route.slice(query);
  if (path.startsWith("rule/")) {
    const cut = path.indexOf("/", 5);
    path = cut < 0 ? path : path.slice(0, cut + 1) + readableId(path.slice(cut + 1));
  } else {
    const cut = path.indexOf("/");
    path = cut < 0 ? readableId(path) : readableId(path.slice(0, cut)) + "/" + readableId(path.slice(cut + 1));
  }
  return path + tail;
}

// An id's slashes stay encoded when decoding them would make a `.` or `..` segment, such as the
// workspace-root unit `unit:repository/.`: a browser resolves those segments away before the
// report reads the URL, so `/entity/unit:repository/./` would open `unit:repository`.
function readableId(id: string): string {
  const colons = id.replace(/%3A/gi, ":");
  const slashes = colons.replace(/%2F/gi, "/");
  return slashes.split("/").some(part => part === "." || part === "..") ? colons : slashes;
}

/** The `href` for a report route: `#catalog/Crate` in hash mode, `/report/catalog/Crate/` in path mode. */
export function hrefTo(route: string): string {
  route = route.replace(/^#/, "");
  if (mode === "hash") return "#" + route;
  const r = readable(route);
  const query = r.indexOf("?");
  const path = query < 0 ? r : r.slice(0, query);
  const tail = query < 0 ? "" : r.slice(query);
  const page = !path || path === "overview" ? "" : path.replace(/\/?$/, "/");
  return base + "/" + page + tail;
}

/** The route a URL inside the report points at, or `null` for a URL elsewhere. */
export function routeOfUrl(url: URL | Location): string | null {
  if (mode === "hash") return url.hash.replace(/^#/, "");
  if (url.pathname !== base && !url.pathname.startsWith(base + "/")) return null;
  const raw = trimSlashes(url.pathname.slice(base.length), true);
  // Path segments arrive percent-encoded; re-encode each id the way the route parser expects.
  let path: string;
  try {
    const decoded = decodeURIComponent(raw);
    if (decoded.startsWith("rule/")) {
      const rest = raw.slice(5);
      const cut = rest.indexOf("/");
      path = cut < 0 ? decoded : "rule/" + rest.slice(0, cut) + "/" + encodeURIComponent(decodeURIComponent(rest.slice(cut + 1)));
    } else {
      const cut = decoded.indexOf("/");
      path = cut < 0 ? decoded : decoded.slice(0, cut + 1) + encodeURIComponent(decoded.slice(cut + 1));
    }
  } catch {
    // A malformed escape, such as a hand-edited `%E0`, opens the not-found page instead of no page.
    path = raw;
  }
  return path + url.search;
}

/** The current route, as `#route`, which is what the route parser reads. */
export function currentRoute(): string {
  if (mode === "path" && ROUTE.test(location.hash)) {
    // An old `#route` link opens the same page at its path address.
    const legacy = location.hash.slice(1);
    history.replaceState(history.state, "", hrefTo(legacy));
    return "#" + legacy;
  }
  return "#" + (routeOfUrl(location) ?? "");
}

/** The query the address holds now. `replaceRoute` changes it without handing a page a new route. */
export function liveQuery(): URLSearchParams {
  const live = currentRoute().slice(1);
  const at = live.indexOf("?");
  return new URLSearchParams(at < 0 ? "" : live.slice(at + 1));
}

/** Keep the filter with the map's history entry without navigating on each keystroke. */
export function rememberMapFilter(value: string): void {
  const params = liveQuery();
  if (params.get("view") !== "map") return;
  if (value) params.set("q", value);
  else params.delete("q");
  replaceRoute(currentRoute().slice(1).split("?")[0] + "?" + params);
}

/** Open a route, adding a history entry. */
export function go(route: string): void {
  route = route.replace(/^#/, "");
  if (mode === "hash") {
    location.hash = route;
    return;
  }
  // Like a hash link to the current hash, a link to this page adds no history entry.
  const target = hrefTo(route);
  if (target !== location.pathname + location.search) history.pushState(null, "", target);
  dispatchEvent(new PopStateEvent("popstate", { state: null }));
}

/** Rewrite the address to a route without a new history entry, such as when a filter changes. */
export function replaceRoute(route: string): void {
  const want = hrefTo(route);
  const now = mode === "hash" ? location.hash : location.pathname + location.search;
  if (now !== want) history.replaceState(history.state, "", mode === "hash" ? want : want + location.hash);
}

/**
 * Listen for the route changing: `hashchange` in hash mode; in path mode `popstate`, and clicks on
 * links into the report, which open without reloading the page. Returns the function that stops listening.
 */
export function onRouteChange(listener: () => void): () => void {
  if (mode === "hash") {
    addEventListener("hashchange", listener);
    return () => removeEventListener("hashchange", listener);
  }
  const click = (event: MouseEvent) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const anchor = (event.target as Element | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
    if (!anchor || anchor.target && anchor.target !== "_self" || anchor.hasAttribute("download")) return;
    const url = new URL(anchor.href, location.href);
    if (url.origin !== location.origin) return;
    if (url.hash && url.pathname === location.pathname && url.search === location.search && !ROUTE.test(url.hash)) return;
    let route = routeOfUrl(url);
    if (route === null && url.pathname === location.pathname && ROUTE.test(url.hash)) route = url.hash.slice(1);
    if (route === null) return;
    event.preventDefault();
    go(route);
  };
  addEventListener("popstate", listener);
  addEventListener("hashchange", listener);
  document.addEventListener("click", click);
  return () => {
    removeEventListener("popstate", listener);
    removeEventListener("hashchange", listener);
    document.removeEventListener("click", click);
  };
}
