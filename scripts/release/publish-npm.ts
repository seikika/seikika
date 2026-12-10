// Runs without installing dependencies in the protected publication job.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { available, waitForAvailability } from "./prerequisites.ts";
import type { Identity } from "./prerequisites.ts";
import { publishArtifacts } from "./publication.ts";
import type { Publication } from "./publication.ts";

const { values } = parseArgs({ options: { registry: { type: "string" } } });
if (!values.registry) throw Error("expected registry");
const registry = new URL(values.registry);
const manifests: Record<string, string> = {
  ui: "npm/ui-kit/package.json",
  "astro-report": "npm/report-ui/package.json",
  connector: "extensions/connectors/node/package.json",
};
const allowed = Object.keys(manifests);
const selected = new Set(
  (process.env.APPROVED_PACKAGES ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((n) => "@seikika/" + n),
);
if (
  !selected.size ||
  [...selected].some((n) => !allowed.includes(n.slice("@seikika/".length)))
)
  throw Error("unexpected approved npm selection");
const directory = "npm-packages";
const run = (name: string, ...args: string[]) =>
  execFileSync(name, args, { encoding: "utf8" }).trim();
const packages = new Map<
  string,
  { file: string; version: string; digest: string }
>();
for (const short of allowed) {
  const name = "@seikika/" + short;
  const matches = readdirSync(directory).filter(
    (f) => f.startsWith("seikika-" + short + "-") && f.endsWith(".tgz"),
  );
  if (matches.length !== 1) throw Error("expected one tarball for " + name);
  const file = resolve(directory, matches[0]);
  const manifest = JSON.parse(
    run("tar", "-xOzf", file, "package/package.json"),
  );
  if (manifest.name !== name || !/^\d+\.\d+\.\d+$/.test(manifest.version))
    throw Error("unexpected package manifest: " + file);
  const reviewed = JSON.parse(readFileSync(manifests[short], "utf8"));
  if (reviewed.name !== name || manifest.version !== reviewed.version)
    throw Error(
      "packed version differs from the reviewed manifest for " + name,
    );
  const digest =
    "sha512-" +
    createHash("sha512").update(readFileSync(file)).digest("base64");
  packages.set(name, { file, version: manifest.version, digest });
  if (short === "connector" && !selected.has(name)) continue;
  appendFileSync(
    process.env.GITHUB_OUTPUT!,
    short + "-version=" + manifest.version + "\n",
  );
}
const planPath = ".changeset/release-plan.json";
const config = JSON.parse(readFileSync(".changeset/config.json", "utf8"));
const manual = process.env.MANUAL_RELEASE === "true";
const plan: Publication & { identities?: Record<string, Identity> } =
  !manual && config.releaseGraph
    ? JSON.parse(readFileSync(planPath, "utf8"))
    : {
        artifacts: [...packages.keys()],
        prerequisites: config.releaseGraph?.edges.filter(
          (e: { effect: string }) => e.effect === "publishAfter",
        ) ?? [{ from: "@seikika/ui", to: "@seikika/astro-report" }],
      };
async function verified(name: string) {
  const pkg = packages.get(name);
  if (!pkg) {
    const id = plan.identities?.[name];
    if (!id)
      throw Error(
        "no verified npm publication prerequisite adapter for " + name,
      );
    return waitForAvailability(() => available(id));
  }
  const path = new URL(encodeURIComponent(name) + "/" + pkg.version, registry);
  const response = await fetch(path, { signal: AbortSignal.timeout(20000) });
  if (response.status === 404) return false;
  if (!response.ok)
    throw Error("registry returned " + response.status + " for " + name);
  const actual = await response.json();
  if (
    actual.name !== name ||
    actual.version !== pkg.version ||
    (selected.has(name) && actual.dist?.integrity !== pkg.digest)
  )
    throw Error(
      name + " differs from the verified tarball or expected identity",
    );
  return true;
}
await publishArtifacts(plan, selected, verified, async (name) => {
  const pkg = packages.get(name)!;
  run(
    "npm",
    "publish",
    pkg.file,
    "--registry=" + registry.href,
    "--access",
    "public",
    "--ignore-scripts",
  );
  // A successful write may take time to become visible on the read endpoint.
  const url = new URL(encodeURIComponent(name) + "/" + pkg.version, registry);
  run(
    "curl",
    "--fail",
    "--silent",
    "--show-error",
    "--retry-all-errors",
    "--retry",
    "24",
    "--retry-delay",
    "10",
    "--retry-max-time",
    "240",
    "--max-time",
    "20",
    "--output",
    "/dev/null",
    url.href,
  );
});
