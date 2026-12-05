// Crasher: on even-numbered process runs it dies after the third record of a full read. The
// records sent before the crash are kept, but nothing is deleted, because the snapshot never
// closed. Seikika delivers the resync again to the next process.
connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    let n = 0;
    for (const s of await upstream.list()) {
      if (SESSION % 2 === 0 && ++n === 4) crash("vendor SDK panicked: index out of bounds");
      out.record(kind, s.id, s.data);
    }
    out.snapshotComplete(kind);
  },
  async refresh(kind, ids, out) {
    for (const id of ids) {
      const s = await upstream.get(id);
      s ? out.record(kind, id, s.data) : out.notFound(kind, id);
    }
  },
});
