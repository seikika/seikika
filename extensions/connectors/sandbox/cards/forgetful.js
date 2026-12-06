// Forgetful: every second full read gets an empty page, as some APIs return under load.
// Mirroring that would wipe the catalog; Seikika holds deletes that reach 90% of a kind.
let reads = 0;

connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    upstream.empty = reads++ % 2 === 1;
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
