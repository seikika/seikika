import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { readChangesets } from "@changesets/read";
import { assembleReleasePlan } from "@changesets/assemble-release-plan";
import { applyReleasePlan } from "@changesets/apply-release-plan";
import { validateConfig } from "@changesets/config";
import type { NewChangeset, Packages, PackageJSON } from "@changesets/types";
import { checkedPath, json, loadRegistry, manifest, pythonProject, read } from "./registry.ts";
import type { Settings } from "./registry.ts";
import { cargoEdit, cargoVersion, pythonEdit, yamlEdit } from "./portable.ts";
import { fields, packageLockEdit, validateRanges } from "./npm-lock.ts";
import type { NpmPackage } from "./npm-lock.ts";
import { impactPlan, raise, rank } from "./impact.ts";
import type { Bump } from "./impact.ts";
import { nativeEdges } from "./native-edges.ts";
import { compareOutputs } from "./output-digests.ts";
import { candidateRecord } from "./candidate.ts";
import { install } from "./transaction.ts";

function changesetSource(changeset: NewChangeset) {
  const front = changeset.releases
    .map((release) => JSON.stringify(release.name) + ": " + release.type)
    .join("\n");
  return "---\n" + front + "\n---\n\n" + changeset.summary + "\n";
}

// File order is the directory read, so compare the planned objects by id.
function mirrorOf(changesets: NewChangeset[]) {
  return changesets
    .map((changeset) => ({
      id: changeset.id,
      summary: changeset.summary,
      releases: changeset.releases.map((release) => ({
        name: release.name,
        type: release.type,
      })),
      ...(changeset.metadata === undefined
        ? {}
        : { metadata: changeset.metadata }),
    }))
    .sort((a, b) => a.id.localeCompare(b.id));
}

async function main() {
  const { values } = parseArgs({
    options: {
      root: { type: "string" },
      "dry-run": { type: "boolean" },
      "list-registry": { type: "boolean" },
      "check-outputs": { type: "boolean" },
    },
  });
  const root = realpathSync(
    values.root ?? resolve(import.meta.dirname, "../.."),
  );
  const settingsPath = checkedPath(root, ".changeset/config.json");
  const settings: Settings = JSON.parse(read(settingsPath));
  const registry = loadRegistry(root, settings);
  if (values["check-outputs"]) {
    if (values["list-registry"] || values["dry-run"])
      throw Error("choose one planner operation");
    const declared = settings.releaseGraph?.outputs;
    const mismatches =
      declared && Object.keys(declared).length
        ? compareOutputs(root, declared).changed
        : [];
    if (mismatches.length)
      throw Error(
        "built outputs differ from the reviewed candidate: " +
          mismatches.join(", "),
      );
    console.log("Reviewed output digests match");
    return;
  }
  if (values["list-registry"]) {
    for (const [name, entry] of [...registry].sort(([a], [b]) =>
      a.localeCompare(b),
    ))
      console.log(
        [name, entry.kind, relative(root, entry.path), entry.source].join("\t"),
      );
    return;
  }
  if (
    ["pre", "pre.json"].some((name) =>
      existsSync(join(root, ".changeset", name)),
    )
  )
    throw Error("prerelease state is unsupported");
  const changes = (await readChangesets(root)).sort((a, b) =>
    a.id < b.id ? -1 : a.id > b.id ? 1 : 0,
  );
  if (!changes.length) {
    console.log("No pending changesets");
    return;
  }
  const consumed = changes.map((c) =>
    checkedPath(root, ".changeset/" + c.id + ".md"),
  );
  const configured = settings.releaseGraph ?? { edges: [] };
  const native = nativeEdges(root, registry, configured);
  const graph = {
    ...configured,
    edges: [...configured.edges, ...native],
  };
  const units = new Map<string, string | null>();
  for (const [name, { kind }] of registry)
    units.set(name, kind === "npm" || kind === "pypi" ? name : "seikika");
  for (const name of [
    ...(graph.inputs ?? []),
    ...Object.keys(graph.outputs ?? {}),
  ]) {
    if (typeof name !== "string" || !name || units.has(name))
      throw Error("duplicate or invalid graph node: " + name);
    units.set(name, null);
  }
  const outputs =
    graph.outputs && Object.keys(graph.outputs).length
      ? compareOutputs(root, graph.outputs, process.env.RELEASE_OUTPUT_EVIDENCE)
      : undefined;
  const direct = new Map<string, Bump>();
  let portable = false;
  let npmRequested = false;

  for (const c of changes) {
    if (!c.releases.length) throw Error(c.id + ": empty frontmatter");
    for (const release of c.releases) {
      const unit = units.get(release.name);
      if (unit === undefined)
        throw Error(c.id + ": unknown package " + release.name);
      if (release.type === "none")
        throw Error(c.id + ": author a patch, minor or major change");
      raise(direct, release.name, release.type);
      if (unit === null) continue;
      const kind = registry.get(release.name)!.kind;
      if (kind === "npm") npmRequested = true;
      if (kind !== "npm" && kind !== "pypi") {
        portable = true;
        release.name = "seikika";
      }
    }
    // A mixed intent can name several aliases of the same portable tag.
    // The SDK uses the first matching entry to choose its changelog heading.
    const byName = new Map<string, (typeof c.releases)[number]>();
    for (const r of c.releases) {
      if (units.get(r.name) === null) continue;
      const old = byName.get(r.name);
      if (!old || rank[r.type] > rank[old.type]) byName.set(r.name, r);
    }
    c.releases = [...byName.values()];
  }
  const group = registry.get("seikika");
  if (portable && group?.kind !== "cargo-workspace")
    throw Error("portable changes require seikika (cargo-workspace)");
  if (settings.ignore?.length) throw Error("ignored packages are unsupported");
  // The portable group has one public tag. Collapse its aliases before calling the SDK.
  function groups(value: string[][] = []) {
    return value
      .map((names) => [
        ...new Set(
          names.map((name) => {
            if (!registry.has(name)) throw Error("unknown fixed/linked package " + name);
            return units.get(name)!;
          }),
        ),
      ])
      .filter((names) => names.length > 1)
      .map((names) => {
        if (group?.kind === "cargo-workspace" && names.includes("seikika"))
          throw Error(
            "portable and npm packages cannot share a fixed/linked group",
          );
        return names;
      });
  }
  const stage = mkdtempSync(join(tmpdir(), "seikika-release-"));
  const edits = new Map<string, string>();
  const inputs = new Set([settingsPath, ...consumed]);
  function edit(path: string, content: string) {
    checkedPath(root, path);
    if (edits.has(path) || inputs.has(path))
      throw Error("overlapping release outputs: " + path);
    edits.set(path, content);
  }
  try {
    const packages: Packages = {
      rootDir: stage,
      rootPackage: {
        dir: stage,
        packageJson: { name: "//", version: "0.0.0", private: true },
      },
      packages: [],
      tool: { type: "root" },
    };
    const npm = new Map<string, NpmPackage>();
    const destinations = new Map<string, { dir: string; log: string }>();
    const changesDir = join(stage, ".changeset");
    mkdirSync(changesDir);
    function stagePackage(pkg: PackageJSON, source: string, log: string) {
      checkedPath(root, log);
      const dir = join(stage, String(packages.packages.length));
      mkdirSync(dir);
      writeFileSync(join(dir, "package.json"), source);
      if (existsSync(log)) writeFileSync(join(dir, "CHANGELOG.md"), read(log));
      packages.packages.push({ dir, packageJson: pkg });
      destinations.set(pkg.name, { dir, log });
    }
    for (const [name, { kind, path }] of registry) {
      if (kind === "pypi") {
        const pkg = pythonProject(read(path));
        stagePackage(pkg, json(pkg), join(dirname(path), "CHANGELOG.md"));
      }
      if (kind !== "npm") continue;
      const original = manifest(path);
      if (
        group?.kind === "cargo-workspace" &&
        fields.some((field) => Object.hasOwn(original[field] ?? {}, "seikika"))
      )
        throw Error(
          "npm dependencies cannot reference the portable release group",
        );
      npm.set(name, { path, original, updated: original });
      stagePackage(original, read(path), join(dirname(path), "CHANGELOG.md"));
    }
    if (
      (portable || settings.releaseGraph) &&
      group?.kind === "cargo-workspace"
    ) {
      const pkg = {
        name: "seikika",
        version: cargoVersion(read(group.path)),
        private: true,
      };
      stagePackage(
        pkg,
        json(pkg),
        checkedPath(root, settings.changelog ?? "CHANGELOG.md"),
      );
    }
    const validation = validateConfig(
      {
        privatePackages: { version: true, tag: false },
        format: false,
        changelog: "@changesets/changelog-git",
        fixed: groups(settings.fixed),
        linked: groups(settings.linked),
        updateInternalDependencies:
          settings.updateInternalDependencies ?? "patch",
      },
      packages,
    );
    if (validation.errors) throw Error(validation.errors.join("\n"));
    const config = validation.config;
    let syntheticId = "dependency-impact";
    while (changes.some((c) => c.id === syntheticId)) syntheticId += "-derived";
    function derivedChangeset(floors: Map<string, Bump>, text: string) {
      return {
        id: syntheticId,
        summary: text,
        releases: [...floors]
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([name, type]) => ({ name, type })),
      };
    }
    function assemble(floors: Map<string, Bump>, text: string) {
      const derived = derivedChangeset(floors, text);
      return assembleReleasePlan(
        floors.size ? [...changes, derived] : changes,
        packages,
        config,
        undefined,
      );
    }
    const impact = impactPlan(
      graph,
      units,
      direct,
      outputs?.changed ?? [],
      (floors) =>
        new Map(
          assemble(floors, "Cross-ecosystem dependencies").releases.flatMap(
            (r) => (r.type === "none" ? [] : [[r.name, r.type] as const]),
          ),
        ),
    );
    const reasons = impact.applied
      .map((e) => e.from + " -> " + e.to + " (" + e.effect + "): " + e.reason)
      .sort();
    const summary = [
      "Release dependency changes.",
      ...reasons.map((reason) => "- " + reason),
    ].join("\n");
    // The planner keeps these objects. The stage files mirror them, including
    // the synthetic changeset, so a later read matches. Planning does not use that read.
    const planned = impact.floors.size
      ? [...changes, derivedChangeset(impact.floors, summary)]
      : [...changes];
    for (const changeset of planned)
      writeFileSync(
        join(changesDir, changeset.id + ".md"),
        changesetSource(changeset),
      );
    const mirrored = mirrorOf(await readChangesets(stage));
    const expected = mirrorOf(planned);
    if (!isDeepStrictEqual(mirrored, expected))
      throw Error(
        "staged changesets do not match the planned changesets: " +
          JSON.stringify({ mirrored, expected }),
      );
    const plan = assembleReleasePlan(planned, packages, config, undefined);
    if (!plan.releases.length && !impact.applied.length)
      throw Error(
        "changesets produced no versioned release or verification work",
      );
    npmRequested ||= plan.releases.some((r) => npm.has(r.name));
    if (npmRequested) validateRanges(root, npm);
    if (outputs?.changed.length) {
      for (const name of outputs.changed) {
        if (
          !impact.applied.some(
            (edge) => edge.from === name && edge.effect !== "verify",
          )
        )
          throw Error(
            "changed output has no release or build consumer: " + name,
          );
      }
      edit(outputs.path, json(outputs.next));
    }
    for (const [name, bump] of [...direct].sort())
      console.log("impact: requested " + name + " " + bump);
    for (const name of outputs?.changed ?? [])
      console.log("impact: built output changed: " + name);
    for (const line of reasons) console.log("impact: " + line);
    for (const r of plan.releases)
      if (r.type !== "none")
        console.log(
          "impact: version " +
            r.name +
            " " +
            r.oldVersion +
            " -> " +
            r.newVersion,
        );
    if (settings.releaseGraph) {
      const record = candidateRecord(
        graph,
        units,
        direct,
        outputs?.changed ?? [],
        registry,
        packages,
        plan,
        impact,
        native,
      );
      edit(checkedPath(root, ".changeset/release-plan.json"), json(record));
      for (const [name, unit] of [...units].sort()) {
        if (unit && name !== unit && impact.releases.has(unit))
          console.log("impact: " + name + " ships on the " + unit + " tag");
      }
      for (const e of impact.order)
        console.log(
          "impact: publish " + e.to + " after " + e.from + ": " + e.reason,
        );
      if (impact.order.length)
        for (const [i, wave] of impact.waves.entries())
          console.log(
            "impact: publication stage " + (i + 1) + ": " + wave.join(", "),
          );
    }
    await applyReleasePlan(
      plan,
      packages,
      config,
      undefined,
      import.meta.dirname,
    );
    for (const c of changes) {
      if (existsSync(join(changesDir, c.id + ".md")))
        throw Error("SDK did not consume " + c.id);
    }
    for (const release of plan.releases) {
      const { name, oldVersion, newVersion, type } = release;
      if (!newVersion) throw Error("SDK returned no version for " + name);
      const { dir, log } = destinations.get(name)!;
      const pkg = npm.get(name);
      if (pkg) {
        const file = join(dir, "package.json");
        pkg.updated = manifest(file);
        if (read(pkg.path) !== read(file)) edit(pkg.path, read(file));
        if (type !== "none") console.log(name + " -> " + newVersion);
      } else if (registry.get(name)?.kind === "pypi") {
        const path = registry.get(name)!.path;
        edit(path, pythonEdit(read(path), newVersion));
        console.log(name + " -> " + newVersion);
      } else if (group) {
        edit(group.path, cargoEdit(read(group.path), newVersion));
        for (const [name, { kind, path }] of registry) {
          if (kind === "seikika-package")
            edit(path, yamlEdit(read(path), newVersion));
          if (kind === "plugin") {
            const dir = dirname(path);
            const manifests = [
              path,
              join(dir, ".claude-plugin/plugin.json"),
              join(dir, ".cursor-plugin/plugin.json"),
            ];
            for (const file of manifests) {
              const manifestPath = checkedPath(root, file);
              const plugin = manifest(manifestPath);
              if (plugin?.name !== name || typeof plugin.version !== "string")
                throw Error("invalid release plugin manifest: " + file);
              edit(manifestPath, json({ ...plugin, version: newVersion }));
            }
          }
        }
        console.log("seikika " + oldVersion + " -> " + newVersion);
      }
      if (type !== "none") {
        let notes = read(join(dir, "CHANGELOG.md"));
        // cargo-dist takes the GitHub Release body from the workspace changelog.
        if (name === "seikika") {
          const heading = "## " + newVersion + "\n";
          notes = notes.replace(heading, heading +
            "\n[Install the CLI and matching connectors](https://seikika.com/start/install/).\n");
        }
        edit(log, notes);
      }
    }
    if (npmRequested) {
      const lock = packageLockEdit(root, npm);
      if (lock) edit(lock.path, lock.content);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
  for (const path of edits.keys())
    console.log("update " + relative(root, path));
  for (const path of consumed) console.log("remove " + relative(root, path));
  if (!values["dry-run"]) install(root, edits, consumed);
}

main().catch((error) => {
  console.error("error:", error.message);
  process.exitCode = 1;
});
