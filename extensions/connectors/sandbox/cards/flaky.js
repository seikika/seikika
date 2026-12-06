// Flaky upstream: 30% of calls answer 503. A refresh reports per-id errors and completes
// partial. A failed list fails the resync and asks Seikika to retry it in a second (the `retry`
// feature); meanwhile the catalog keeps its last good data.
upstream.fail = 0.3;

connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    let services;
    try {
      services = await upstream.list();
    } catch (e) {
      out.retryAfter(1);
      throw e;
    }
    for (const s of services) out.record(kind, s.id, s.data);
    out.snapshotComplete(kind);
  },
  async refresh(kind, ids, out) {
    for (const id of ids) {
      try {
        const s = await upstream.get(id);
        s ? out.record(kind, id, s.data) : out.notFound(kind, id);
      } catch (e) {
        out.error("upstream_unavailable", e.message, id);
      }
    }
  },
});
