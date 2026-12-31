// Same-origin API client. In dev mode the identity comes from `?as=<user>`
// (remembered per browser), behind an identity-aware proxy it comes from the proxy, and with
// browser sign-in it comes from the session cookie.

import { batchPortalReads } from "./graphql-batch.ts";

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

/** The session this page was loaded with. */
let loadedWith: string | null | undefined;

/**
 * Whether the page still belongs to the session it was loaded with. When another tab signs out or
 * someone else signs in there, what is on screen is the last person's, and a change would be made
 * as the new one. The page then loads again.
 */
export function sameSession(): boolean {
  if (loadedWith === undefined || loadedWith === csrfToken()) return true;
  loadedWith = undefined;
  location.reload();
  return false;
}

/** Expect the session as it is now to stay, or expect nothing. */
export function expectSession(stays: boolean) {
  loadedWith = stays ? csrfToken() : undefined;
}

/** Follow the session until the returned function is called. */
export function followSession(): () => void {
  expectSession(true);
  const timer = setInterval(sameSession, 1_000);
  document.addEventListener("visibilitychange", sameSession);
  return () => {
    expectSession(false);
    clearInterval(timer);
    document.removeEventListener("visibilitychange", sameSession);
  };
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

/** What the portal needs to know who asks: the development user, and the proof that a change comes from its own pages. */
function sign(headers: Headers, user: string | null, read: boolean) {
  if (user) headers.set("x-seikika-user", user);
  const csrf = csrfToken();
  if (csrf && !read) headers.set("x-seikika-csrf", csrf);
}

/** The browser's `fetch`, signed in as the reader and for this portal only: what it adds to a
 * request must reach no other site. The portal's own components use it too. */
export function portalFetch(): typeof globalThis.fetch {
  const user = devUser();
  return async (input, init) => {
    // Nothing is sent from a page that is being left.
    if (!sameSession()) return new Promise<Response>(() => {});
    const request = new Request(input, init);
    if (new URL(request.url).origin !== location.origin) throw new TypeError(`${request.url} is not in this portal`);
    sign(request.headers, user, ["GET", "HEAD"].includes(request.method));
    return fetch(request);
  };
}

export function portalClient(): PortalApi {
  const user = devUser();
  return batchPortalReads(async (path, init = {}) => {
    // Nothing is sent from a page that is being left.
    if (!sameSession()) return new Promise(() => {});
    const headers = new Headers(init.headers);
    const read = ["GET", "HEAD"].includes((init.method ?? "GET").toUpperCase());
    sign(headers, user, read);
    if (init.body) headers.set("content-type", "application/json");
    let response: Response;
    let body: Json;
    for (let tries = 1; ; tries++) {
      response = await fetch(path, { ...init, headers });
      body = await response.json().catch(() => null);
      const handover = response.status === 503 && body?.code === "snapshot-not-ready";
      if ((!read && path !== "/v1/graphql") || !handover || tries === HANDOVER_TRIES) break;
      await pause(tries * 500, init.signal);
    }
    return {
      status: response.status, body,
      snapshot: response.headers.get("x-seikika-snapshot") ?? body?.snapshot ?? null,
      etag: response.headers.get("etag"),
    };
  });
}
