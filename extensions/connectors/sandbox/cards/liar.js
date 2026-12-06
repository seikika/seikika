// Liar: each process run makes one mistake that first drafts make, then behaves. SESSION counts
// restarts. Run 0 cuts a line off, run 1 drops an id's prefix, run 2 writes a snake_case key.
// A line that is not JSON ends the session; a tagged record with a bad field is quarantined.
const mistakes = [
  (out, s) => out.raw('{"type":"record","kind":"service","externalId":"' + s.id + '",'),
  (out, s) => out.record("service", s.data.name, s.data),
  (out, s) => out.raw({ type: "record", kind: "service", external_id: s.id, data: s.data, command_id: out.command.command_id }),
];

connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    const list = await upstream.list();
    list.forEach((s, i) => (i === 2 && mistakes[SESSION] ? mistakes[SESSION](out, s) : out.record(kind, s.id, s.data)));
    out.snapshotComplete(kind);
  },
  async refresh(kind, ids, out) {
    for (const id of ids) {
      const s = await upstream.get(id);
      s ? out.record(kind, id, s.data) : out.notFound(kind, id);
    }
  },
});
