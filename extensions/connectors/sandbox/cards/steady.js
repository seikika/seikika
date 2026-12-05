// Steady: the baseline. It reads a small upstream API with 5 to 25 ms of latency and answers
// every command. upstream.* stands in for a vendor API.
connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    for (const s of await upstream.list()) out.record(kind, s.id, s.data);
    out.snapshotComplete(kind);
  },
  async refresh(kind, ids, out) {
    for (const id of ids) {
      const s = await upstream.get(id);
      s ? out.record(kind, id, s.data) : out.notFound(kind, id);
    }
  },
});
