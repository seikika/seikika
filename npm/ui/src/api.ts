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

/** The browser's `fetch`, signed in as the reader and for this portal only: what it adds to a
 * request must reach no other site. The portal's own components use it too. */
export function portalFetch(): typeof globalThis.fetch {
  const user = devUser();
  return async (input, init) => {
    const request = new Request(input, init);
    if (new URL(request.url).origin !== location.origin) throw new TypeError(`${request.url} is not in this portal`);
    if (user) request.headers.set("x-seikika-user", user);
    const csrf = csrfToken();
    if (csrf && !["GET", "HEAD"].includes(request.method)) request.headers.set("x-seikika-csrf", csrf);
    return fetch(request);
  };
}

export function portalClient(): PortalApi {
  const ask = portalFetch();
  return async (path, init = {}) => {
    const headers = new Headers(init.headers);
    if (init.body) headers.set("content-type", "application/json");
    const response = await ask(path, { ...init, headers });
    const body = await response.json().catch(() => null);
    return {
      status: response.status, body,
      snapshot: response.headers.get("x-seikika-snapshot") ?? body?.snapshot ?? null,
      etag: response.headers.get("etag"),
    };
  };
}
