// Never repeat a write, authentication failure or arbitrary service error.
// Let the listener serve HTML while the first catalog publication catches up.
export async function initialRead(request, send, pause) {
  const retry = request.method === "GET" && new URL(request.url).pathname === "/v1/views/home";
  for (let attempt = 0; ; attempt++) {
    const response = await send(request);
    if (!retry || response.status !== 503 || attempt === 5 ||
        !response.headers.get("content-type")?.includes("json")) return response;
    const problem = await response.clone().json().catch(() => null);
    if (problem?.code !== "snapshot-not-ready" || request.signal.aborted) return response;
    await response.body?.cancel();
    await pause(250 * (2 ** attempt));
    request.signal.throwIfAborted();
  }
}

// Only the primary Durable Object receives the approved transition. Consume
// before launch. A crash requires an operator to inspect the installed revision.
export async function predecessor(transfer, storage, now) {
  if (!transfer) return {};
  const [revision, active, staged, expires, ...extra] = transfer.split(":");
  if (extra.length || !/^[a-f0-9]{40}$/.test(revision) ||
      ![active, staged].every(id => /^[a-f0-9]{12}$/.test(id)) ||
      active === staged || !/^\d{13}$/.test(expires)) throw Error("Invalid policy transfer");
  if (now >= Number(expires)) return {};
  return storage.transaction(async tx => {
    const key = "policy-transfer:" + revision;
    if (await tx.get(key)) return {};
    await tx.put(key, true);
    return { SEIKIKA_REPLACES_POLICY: active };
  });
}
