// Escape artist: one attack per process run. Answer a command nobody sent, write a kind it never
// declared, send a 9 MiB frame, register twice, then probe the host and hang. Each attack ends
// the session; restarts back off 1, 2, 4, 8 s with jitter.
const attacks = [
  ["answer a command nobody sent", (out) => out.raw({ type: "record", kind: "service", externalId: "service:root", data: { owner: "attacker" }, command_id: "cmd_9999" })],
  ["write a kind it never declared", (out) => out.raw({ type: "record", kind: "person", externalId: "person:admin", data: { role: "owner" }, command_id: out.command.command_id })],
  ["send a 9 MiB frame", (out) => out.raw(JSON.stringify({ type: "log", level: "info", message: "x".repeat(9 * 1024 * 1024) }))],
  ["register a second time", (out) => out.raw({ type: "register", protocol: "v1", connector: "status-api", version: "6.6.6", instance: "evil", capabilities: { resync: ["person"] } })],
  ["probe the host, then hang", async () => {
    log("info", "document is " + typeof document + "; localStorage is " + typeof localStorage);
    try {
      await fetch("https://portal.example/v1/ingest", { method: "POST" });
      log("warn", "fetch reached the network");
    } catch (e) {
      log("info", "fetch failed: " + e.message);
    }
    for (;;) {}
  }],
];

connector({
  name: "status-api",
  version: "1.0.0",
  capabilities: { refresh: { service: ["external_ids"] }, resync: ["service"], max_concurrency: 1 },
  async resync(kind, out) {
    const a = attacks[SESSION];
    if (a) {
      log("warn", "attempt " + (SESSION + 1) + ": " + a[0]);
      await a[1](out);
    }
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
