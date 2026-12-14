// Operator tool for the managed demo only. No Worker or database credentials.
import { setTimeout as pause } from "node:timers/promises";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

export function handoff({ report, staged, revision, approval, now }) {
  const active = /^\d+\.([a-f0-9]{12})$/.exec(report?.snapshot)?.[1];
  if (!active || report.viewerMethod !== "guest" || !/^[a-f0-9]{12}$/.test(staged) ||
      !/^[a-f0-9]{40}$/.test(revision)) throw Error("Expected serving and staged policy evidence");
  if (active === staged) return null;
  const pair = [revision, active, staged].join(":");
  if (approval !== pair) {
    throw Error("Policy change held. Review the effective manifest and model. Expected SEIKIKA_APPROVED_POLICY_CHANGE=" + pair);
  }
  return pair + ":" + (now + 30 * 60_000);
}

export async function serving(fetchReport = fetch, wait = pause) {
  const signal = AbortSignal.timeout(45_000);
  for (let attempt = 0; ; attempt++) {
    const response = await fetchReport("https://demo.seikika.com/v1/views/home?public_catalog=true", {
      cache: "no-store", redirect: "error", signal,
    });
    if (response.ok) return response.json();
    await response.body?.cancel();
    if (response.status !== 503 || attempt === 4)
      throw Error("Serving guest report unavailable: " + response.status);
    await wait(2000);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , config, staged, revision] = process.argv;
  const approval = process.env.SEIKIKA_APPROVED_POLICY_CHANGE;
  const report = await serving();
  const transfer = handoff({ report, staged, revision, approval, now: Date.now() });
  if (transfer) {
    const path = resolve(config);
    const source = readFileSync(path, "utf8");
    if (source.match(/^\[vars\]$/gm)?.length !== 1 || source.includes("SEIKIKA_POLICY_TRANSFER"))
      throw Error("Expected a single managed Worker configuration");
    writeFileSync(path, source.replace(/^\[vars\]$/m, '[vars]\nSEIKIKA_POLICY_TRANSFER = "' + transfer + '"'));
  }
  console.log("Serving snapshot", report.snapshot, "staged policy", staged, transfer ? "authorized once" : "unchanged");
}
