// First draft: the connector most people write first. It works in a demo and fails conformance
// three ways: no snapshot marker, silence for missing ids, and a timestamp inside data, which
// makes every read look like a change.
connector({
  name: "status-api",
  version: "0.1.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"] },
  async resync(kind, out) {
    for (const s of await upstream.list()) out.record(kind, s.id, { ...s.data, fetchedAt: Date.now() });
  },
  async refresh(kind, ids, out) {
    for (const id of ids) {
      const s = await upstream.get(id);
      if (s) out.record(kind, id, { ...s.data, fetchedAt: Date.now() });
    }
  },
});
