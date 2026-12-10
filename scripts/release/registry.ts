import {
  existsSync,
  globSync,
  lstatSync,
  readFileSync,
  realpathSync,
  statSync,
} from "node:fs";
import {
  basename,
  dirname,
  isAbsolute,
  relative,
  resolve,
  sep,
} from "node:path";
import { parse as yaml } from "yaml";
import type { PackageJSON } from "@changesets/types";
import type { Graph } from "./impact.ts";
import { parse as toml } from "smol-toml";
import semver from "semver";

export type Kind =
  | "pypi"
  | "npm"
  | "cargo-crate"
  | "cargo-workspace"
  | "seikika-package"
  | "action"
  | "plugin";
type Entry = { kind: Kind; path: string };
export type Registry = Map<string, Entry & { source: string }>;
export type Settings = {
  releaseGraph?: Graph;
  registry?: Record<string, Entry>;
  includes?: { kind: Kind; globs: string[] }[];
  changelog?: string;
  fixed?: string[][];
  linked?: string[][];
  ignore?: string[];
  updateInternalDependencies?: "patch" | "minor";
};
export const read = (path: string) => readFileSync(path, "utf8");
export const manifest = (path: string): PackageJSON => JSON.parse(read(path));
export const json = (data: unknown) => JSON.stringify(data, null, 2) + "\n";

export function checkedPath(root: string, name: string): string {
  const path = resolve(root, name);
  const rel = relative(root, path);
  if (
    !rel ||
    rel === ".." ||
    rel.startsWith(".." + sep) ||
    isAbsolute(rel) ||
    realpathSync(dirname(path)) !== dirname(path) ||
    (lstatSync(path, { throwIfNoEntry: false }) &&
      (!statSync(path).isFile() || realpathSync(path) !== path))
  ) {
    throw Error("invalid release file path: " + name);
  }
  return path;
}

export function stable(version: string) {
  if (
    !semver.valid(version) ||
    semver.clean(version) !== version ||
    !/^\d+\.\d+\.\d+$/.test(version)
  )
    throw Error("expected a stable X.Y.Z version, got " + version);
  return version;
}

export function pythonProject(text: string) {
  const project = toml(text).project as { name?: string; version?: string };
  if (!project?.name || !project.version)
    throw Error("expected static [project] name and version in pyproject.toml");
  return { name: project.name, version: stable(project.version) };
}

export function loadRegistry(root: string, config: Settings): Registry {
  const entries: Registry = new Map();
  const paths = new Set<string>();
  function register(name: string, kind: Kind, file: string, source: string) {
    const path = checkedPath(root, file);
    if (
      !existsSync(path) ||
      !name ||
      ![
        "npm",
        "pypi",
        "cargo-workspace",
        "cargo-crate",
        "seikika-package",
        "action",
        "plugin",
      ].includes(kind)
    )
      throw Error("invalid registry entry: " + name);
    const existing = entries.get(name);
    if (existing?.path === path && existing.kind === kind) return;
    if (existing || paths.has(path))
      throw Error("registry conflict: " + name + " " + file);
    if (kind === "npm") {
      const pkg = manifest(path);
      if (basename(path) !== "package.json" || pkg.name !== name || pkg.private)
        throw Error(file + " must declare public package " + name);
      stable(pkg.version);
    }
    if (kind === "pypi" && (basename(path) !== "pyproject.toml" || pythonProject(read(path)).name !== name))
      throw Error(file + " must declare Python project " + name);
    if (kind === "cargo-crate") {
      const pkg = toml(read(path)).package as {
        name: string;
        version: { workspace?: boolean };
      };
      if (
        basename(path) !== "Cargo.toml" ||
        pkg.name !== name ||
        pkg.version?.workspace !== true
      )
        throw Error(file + " must inherit its workspace version: " + name);
    }
    entries.set(name, { kind, path, source });
    paths.add(path);
  }
  for (const [name, { kind, path }] of Object.entries(config.registry ?? {}))
    register(name, kind, path, "explicit");
  for (const { kind, globs } of config.includes ?? []) {
    if (
      !["npm", "seikika-package", "action", "cargo-crate"].includes(kind) ||
      !Array.isArray(globs) ||
      !globs.length
    )
      throw Error("invalid release include");
    for (const glob of globs) {
      if (isAbsolute(glob) || glob.split("/").includes(".."))
        throw Error("invalid include: " + glob);
      for (const rel of globSync(glob, { cwd: root }).sort()) {
        const path = checkedPath(root, rel);
        const name =
          kind === "action"
            ? dirname(rel)
            : kind === "cargo-crate"
              ? (toml(read(path)).package as { name: string }).name
              : kind === "npm"
                ? manifest(path).name
                : yaml(read(path)).name;
        register(name, kind, rel, "include");
      }
    }
  }
  return entries;
}
