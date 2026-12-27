// Same-origin API client. In dev mode the identity comes from `?as=<user>`
// (remembered per browser), behind an identity-aware proxy it comes from the proxy, and with
// browser sign-in it comes from the session cookie.

export type Json = any; // responses are shaped by the server's OpenAPI; typed clients arrive with codegen

const AS_KEY = "seikika.as";

function devUser(): string | null {
  const q = new URLSearchParams(location.search).get("as");
  try {
    if (q) localStorage.setItem(AS_KEY, q);
    return q ?? localStorage.getItem(AS_KEY);
  } catch {
    return q;
  }
}

// A signed-in browser repeats this cookie in a header on each change, which a page on another
// site cannot read. It changes with each sign-in, in any tab, so read it for each request.
export function csrfToken(): string | null {
  return document.cookie.match(/(?:^|;\s*)(?:__Host-)?seikika-csrf=([^;]+)/)?.[1] ?? null;
}

export interface ApiResult {
  status: number;
  body: Json;
  snapshot: string | null;
  etag?: string | null;
}

export type PortalApi = (path: string, init?: RequestInit) => Promise<ApiResult>;

// While a changed configuration takes over, an instance that still has the old one stops answering
// before the load balancer leaves it. The next request reaches another instance.
const HANDOVER_TRIES = 5;

function pause(ms: number, signal?: AbortSignal | null) {
  return new Promise<void>(resolve => {
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener("abort", () => { clearTimeout(timer); resolve(); }, { once: true });
  });
}

export function portalClient(): PortalApi {
  const user = devUser();
  return async (path, init = {}) => {
    const headers = new Headers(init.headers);
    if (user) headers.set("x-seikika-user", user);
    const csrf = csrfToken();
    const read = ["GET", "HEAD"].includes((init.method ?? "GET").toUpperCase());
    if (csrf && !read) headers.set("x-seikika-csrf", csrf);
    if (init.body) headers.set("content-type", "application/json");
    let response: Response;
    let body: Json;
    for (let tries = 1; ; tries++) {
      response = await fetch(path, { ...init, headers });
      body = await response.json().catch(() => null);
      const handover = response.status === 503 && body?.code === "snapshot-not-ready";
      if (!read || !handover || tries === HANDOVER_TRIES) break;
      await pause(tries * 500, init.signal);
    }
    return {
      status: response.status, body,
      snapshot: response.headers.get("x-seikika-snapshot") ?? body?.snapshot ?? null,
      etag: response.headers.get("etag"),
    };
  };
}
