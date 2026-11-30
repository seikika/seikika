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
import { parseArgs } from "node:util";
import { readChangesets } from "@changesets/read";
import { assembleReleasePlan } from "@changesets/assemble-release-plan";
import { applyReleasePlan } from "@changesets/apply-release-plan";
import { validateConfig } from "@changesets/config";
import type { Packages, PackageJSON } from "@changesets/types";
import { checkedPath, json, loadRegistry, manifest, read } from "./registry.ts";
import type { Settings } from "./registry.ts";
import { cargoEdit, cargoVersion, yamlEdit } from "./portable.ts";
import { fields, packageLockEdit, validateRanges } from "./npm-lock.ts";
import type { NpmPackage } from "./npm-lock.ts";
import { install } from "./transaction.ts";

async function main() {
  const { values } = parseArgs({
    options: {
      root: { type: "string" },
      "dry-run": { type: "boolean" },
      "list-registry": { type: "boolean" },
    },
  });
  const root = realpathSync(
    values.root ?? resolve(import.meta.dirname, "../.."),
  );
  const settingsPath = checkedPath(root, ".changeset/config.json");
  const settings: Settings = JSON.parse(read(settingsPath));
  const registry = loadRegistry(root, settings);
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
  let portable = false;
  let npmRequested = false;
  const rank = { none: 0, patch: 1, minor: 2, major: 3 };
  for (const c of changes) {
    if (!c.releases.length) throw Error(c.id + ": empty frontmatter");
    for (const release of c.releases) {
      const entry = registry.get(release.name);
      if (!entry) throw Error(c.id + ": unknown package " + release.name);
      if (release.type === "none")
        throw Error(c.id + ": author a patch, minor or major change");
      if (entry.kind === "npm") npmRequested = true;
      else {
        portable = true;
        release.name = "seikika";
      }
    }
    // A mixed intent can name several aliases of the same portable tag.
    // The SDK uses the first matching entry to choose its changelog heading.
    const byName = new Map<string, (typeof c.releases)[number]>();
    for (const r of c.releases) {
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
            const entry = registry.get(name);
            if (!entry) throw Error("unknown fixed/linked package " + name);
            return entry.kind === "npm" ? name : "seikika";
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
    for (const c of changes)
      writeFileSync(
        join(changesDir, c.id + ".md"),
        read(join(root, ".changeset", c.id + ".md")),
      );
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
    if (npmRequested) validateRanges(root, npm);
    if (portable && group) {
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
    const plan = assembleReleasePlan(changes, packages, config, undefined);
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
      } else if (group) {
        edit(group.path, cargoEdit(read(group.path), newVersion));
        for (const { kind, path } of registry.values())
          if (kind === "seikika-package")
            edit(path, yamlEdit(read(path), newVersion));
        console.log("seikika " + oldVersion + " -> " + newVersion);
      }
      if (type !== "none") edit(log, read(join(dir, "CHANGELOG.md")));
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
