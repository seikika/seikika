import { existsSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { isDeepStrictEqual } from "node:util";
import type { PackageJSON } from "@changesets/types";
import semver from "semver";
import { parse as yaml } from "yaml";
import { checkedPath, json, read } from "./registry.ts";

export const fields = [
  "dependencies",
  "devDependencies",
  "peerDependencies",
  "optionalDependencies",
] as const;
export type NpmPackage = {
  path: string;
  original: PackageJSON;
  updated: PackageJSON;
};
export function validateRanges(
  root: string,
  packages: Map<string, NpmPackage>,
) {
  const pnpm = existsSync(join(root, "pnpm-lock.yaml"));
  if (
    (pnpm && existsSync(join(root, "package-lock.json"))) ||
    ["yarn.lock", "npm-shrinkwrap.json"].some((name) =>
      existsSync(join(root, name)),
    )
  )
    throw Error("expected a single pnpm lockfile or npm package-lock.json v3");
  const lock = pnpm
    ? yaml(read(checkedPath(root, "pnpm-lock.yaml")))
    : undefined;
  if (pnpm && (String(lock?.lockfileVersion) !== "9.0" || !lock.importers))
    throw Error("expected pnpm lockfile v9 with linked workspace importers");
  for (const { original, path } of packages.values()) {
    const importer = lock?.importers[relative(root, dirname(path)) || "."];
    if (pnpm && !importer)
      throw Error("missing pnpm importer for " + original.name);
    for (const field of fields) {
      for (const [name, spec] of Object.entries(original[field] ?? {})) {
        const target = packages.get(name);
        if (!target) continue;
        if (pnpm && /^workspace:[*~^]$/.test(spec)) {
          // pnpm materializes workspace peers in the importer's dependencies.
          const link =
            importer[field]?.[name] ??
            (field === "peerDependencies"
              ? importer.dependencies?.[name]
              : undefined);
          const expected =
            "link:" + relative(dirname(path), dirname(target.path));
          if (link?.specifier !== spec || link.version !== expected)
            throw Error(
              "stale pnpm workspace link for " + original.name + " -> " + name,
            );
          continue;
        }
        if (pnpm || !semver.validRange(spec))
          throw Error("unsupported internal npm range: " + spec);
        if (!semver.satisfies(target.original.version, spec))
          throw Error(
            spec +
              " does not include current workspace version " +
              target.original.version,
          );
      }
    }
  }
}

export function packageLockEdit(
  root: string,
  packages: Map<string, NpmPackage>,
) {
  const path = checkedPath(root, "package-lock.json");
  if (!existsSync(path)) return;
  const lock = JSON.parse(read(path));
  if (lock.lockfileVersion !== 3)
    throw Error("expected npm package-lock.json v3");
  const registered = new Set<string>();
  for (const [name, { path: file, original, updated }] of packages) {
    const key = relative(root, dirname(file));
    registered.add(key);
    const entry = lock.packages[key];
    if (
      !entry ||
      (entry.name ?? name) !== name ||
      (!key && lock.version !== original.version)
    )
      throw Error("stale package-lock.json identity for " + name);
    const link = lock.packages["node_modules/" + name];
    if (key && (!link?.link || link.resolved !== key))
      throw Error("missing npm workspace link for " + name);
    for (const field of ["version", ...fields] as const) {
      if (!isDeepStrictEqual(original[field], entry[field]))
        throw Error("stale package-lock.json for " + name + " " + field);
      if (updated[field] !== undefined) entry[field] = updated[field];
    }
    if (!key) lock.version = updated.version;
  }
  for (const [key, pkg] of Object.entries(lock.packages) as [
    string,
    PackageJSON,
  ][]) {
    if (registered.has(key) || key.split("/").includes("node_modules"))
      continue;
    for (const field of fields) {
      for (const [name, spec] of Object.entries(pkg[field] ?? {})) {
        const target = packages.get(name);
        if (
          target &&
          target.original.version !== target.updated.version &&
          !semver.satisfies(target.updated.version, spec)
        )
          throw Error(
            (key || ".") +
              " " +
              field +
              "." +
              name +
              " needs a range update; align the unregistered importer first",
          );
      }
    }
  }
  return { path, content: json(lock) };
}
