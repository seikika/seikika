// Molasses: a long-tailed upstream. Each call takes about 55 to 670 ms, and 8% stall for 9 s.
// Every wait is a real timer. Give a refresh a 3 s deadline to watch Seikika time it out and
// send cancel.
upstream.latency = () => (rand() < 0.08 ? 9000 : Math.exp(4 + rand() * 2.5));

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
