// Real data: people from dummyjson.com. Where the network is closed, it logs that and uses a
// bundled synthetic sample, so the card behaves the same offline.
const URL = "https://dummyjson.com/users?limit=12&select=firstName,lastName,email,company";

async function people() {
  try {
    const r = await fetch(URL, { signal: AbortSignal.timeout(4000) });
    if (!r.ok) throw new Error("HTTP " + r.status);
    return (await r.json()).users;
  } catch (e) {
    log("warn", "dummyjson.com unreachable (" + e.message + "); using the bundled synthetic sample");
    return BUNDLED_PEOPLE;
  }
}

const toRecord = (u) => ["person:" + u.id, {
  name: u.firstName + " " + u.lastName,
  email: u.email,
  team: u.company && u.company.department,
  title: u.company && u.company.title,
}];

connector({
  name: "dummyjson-users",
  version: "1.0.0",
  capabilities: { refresh: { person: ["external_ids"] }, resync: ["person"], max_concurrency: 1 },
  async resync(kind, out) {
    for (const u of await people()) out.record(kind, ...toRecord(u));
    out.snapshotComplete(kind);
  },
  async refresh(kind, ids, out) {
    const all = await people();
    for (const id of ids) {
      const u = all.find((p) => "person:" + p.id === id);
      u ? out.record(kind, ...toRecord(u)) : out.notFound(kind, id);
    }
  },
});
