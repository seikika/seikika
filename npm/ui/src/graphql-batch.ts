import type { ApiResult, PortalApi } from "./api";

// Match the server's allowlist. Interactive search and long-running operations
// keep independent requests. Never combine different clients or cache results.
const eligible = new Set(["PortalStatus", "PortalUnread", "PortalHome", "EntityTools", "Ownership", "EntityHistory"]);
const endpoint = "/v1/graphql";
const encoder = new TextEncoder();

interface Pending {
  name: string;
  body: string;
  signal?: AbortSignal | null;
  resolve: (response: ApiResult) => void;
  reject: (reason: unknown) => void;
}

/** Collect reads issued during one synchronous render, without a timer. */
export function batchPortalReads(send: PortalApi): PortalApi {
  let pending: Pending[] = [];
  function flush() {
    const queue = pending;
    pending = [];
    let group: Pending[] = [];
    let bytes = 2;
    for (const entry of queue) {
      if (entry.signal?.aborted) {
        entry.reject(entry.signal.reason);
        continue;
      }
      const size = encoder.encode(entry.body).byteLength;
      if (group.length && (group.length === 5 || bytes + size + 1 > 8192 || group.some(e => e.name === entry.name))) {
        void dispatch(send, group);
        group = [];
        bytes = 2;
      }
      bytes += size + (group.length ? 1 : 0);
      group.push(entry);
    }
    if (group.length) void dispatch(send, group);
  }

  return async (path, init) => {
    // Only plain persisted operations with identical fetch options are compatible.
    if (path !== endpoint || init?.method !== "POST" || typeof init.body !== "string" ||
        Object.entries(init).some(([key, value]) => value !== undefined && !["signal", "method", "body"].includes(key))) {
      return send(path, init);
    }
    const { body, signal } = init;
    const { operationName: name, query } = JSON.parse(body);
    if (query != null || !eligible.has(name)) return send(path, init);
    return new Promise<ApiResult>((resolve, reject) => {
      if (!pending.length) queueMicrotask(flush);
      pending.push({ name, body, signal, resolve, reject });
    });
  };
}

async function dispatch(send: PortalApi, group: Pending[]) {
  const controller = new AbortController();
  const listeners = group.map(entry => {
    const cancel = () => {
      entry.reject(entry.signal?.reason);
      if (group.every(e => e.signal?.aborted)) controller.abort();
    };
    entry.signal?.addEventListener("abort", cancel, { once: true });
    return cancel;
  });
  try {
    const single = group.length === 1;
    const body = single ? group[0].body : "[" + group.map(e => e.body).join(",") + "]";
    const response = await send(endpoint, { method: "POST", body, signal: controller.signal });
    if (single || response.status !== 200) {
      for (const entry of group) entry.resolve(response);
      return;
    }
    const results = response.body;
    if (!Array.isArray(results) || results.length !== group.length) {
      throw new Error("Invalid GraphQL batch response");
    }
    group.forEach((entry, i) => {
      const body = results[i];
      const status = body?.errors?.[0]?.extensions?.status;
      entry.resolve({ ...response, body, status: Number.isInteger(status) ? status : 200 });
    });
  } catch (error) {
    for (const entry of group) entry.reject(error);
  } finally {
    group.forEach((entry, i) => entry.signal?.removeEventListener("abort", listeners[i]));
  }
}
