// Node can report success for an empty file, a skipped test or a TODO.
// Keep the normal spec output and require each release suite to run real cases.
import { readdirSync } from "node:fs";
import { basename, resolve } from "node:path";

export default async function* requireCases(events) {
  const pending = new Set(readdirSync(import.meta.dirname)
    .filter(name => name.endsWith(".test.ts"))
    .map(name => resolve(import.meta.dirname, name)));
  // release-host-recovery requires the upload rehearsal even when the source checks pass.
  const recovery = "wait for a new draft, resume interrupted and rate-limited uploads, publish once";
  const host = resolve(import.meta.dirname, "dist-host.test.ts");
  let recovered = false;
  for await (const { type, data } of events) {
    if (type === "test:pass" && data.name === recovery && data.file && resolve(data.file) === host) {
      recovered = !data.skip && !data.todo;
    }
    if (type !== "test:summary" || !data.file) continue;
    const { passed, skipped, todo } = data.counts;
    if (passed > 0 && skipped === 0 && todo === 0) pending.delete(resolve(data.file));
  }
  if (!recovered) {
    process.exitCode = 1;
    yield `Missing release-host-recovery case in dist-host.test.ts: ${recovery}\n`;
  }
  for (const name of pending) {
    process.exitCode = 1;
    yield `Release tests missing, empty, skipped or TODO in ${basename(name)}\n`;
  }
}
