// Acting: steady's reads, plus one action. It lists `retier` in `capabilities.actions`, previews it with
// an effect and a plan, and runs it. The same process reads what it changes (D01M93WWPNRQ4ZACJ7HX61CPY54).
connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1,
                  actions: { retier: { preview: true } } },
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
  async preview(action, cmd, out) {
    const s = await upstream.get(cmd.entity.id);
    if (!s) { out.blocker(`${cmd.entity.id} is not served upstream`); return; }
    out.effect({ resource: s.id, operation: "update", before: { tier: s.data.tier }, after: { tier: cmd.inputs.tier } });
    out.plan({ from: s.data.tier });
  },
  async run(action, cmd, out) {
    out.output("tier", cmd.inputs.tier);
  },
});
