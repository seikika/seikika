import { execFileSync } from "node:child_process";
import { globSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";
import { parse } from "yaml";
import { checkedPath, read } from "./registry.ts";
import type { Registry } from "./registry.ts";
import type { Edge, Graph } from "./impact.ts";

export function nativeEdges(
  root: string,
  registry: Registry,
  graph: Graph,
): Edge[] {
  const edges: Edge[] = [];
  if (graph.cargoDependencies) {
    const { packages } = JSON.parse(
      execFileSync(
        "cargo",
        [
          "metadata",
          "--locked",
          "--offline",
          "--format-version",
          "1",
          "--no-deps",
        ],
        { cwd: root, encoding: "utf8" },
      ),
    );
    const paths = new Map(
      [...registry]
        .filter(([, e]) => e.kind === "cargo-crate")
        .map(([name, e]) => [dirname(e.path), name]),
    );
    for (const pkg of packages) {
      if (paths.get(dirname(pkg.manifest_path)) !== pkg.name) continue;
      const inputs = new Set<string>();
      for (const dep of pkg.dependencies) {
        if (dep.kind === "dev" || !dep.path) continue;
        const name = paths.get(dep.path);
        if (name) inputs.add(name);
      }
      for (const from of inputs)
        edges.push({
          from,
          to: pkg.name,
          effect: "build",
          reason: "Cargo declares a workspace dependency.",
        });
    }
  }
  if (graph.builtinConnectors) {
    for (const [name, entry] of registry) {
      if (entry.kind !== "seikika-package") continue;
      const dir = dirname(entry.path);
      const refs = new Set<string>();
      for (const pattern of parse(read(entry.path)).fragments ?? [
        "fragments/*.yaml",
      ]) {
        if (isAbsolute(pattern) || pattern.split(/[\\/]/).includes(".."))
          throw Error("invalid package fragment glob: " + pattern);
        for (const file of globSync(pattern, { cwd: dir })) {
          const path = checkedPath(root, join(dir, file));
          for (const conn of parse(read(path))?.connectors ?? []) {
            if (
              typeof conn.package === "string" &&
              Object.hasOwn(graph.builtinConnectors, conn.package)
            )
              refs.add(graph.builtinConnectors[conn.package]);
          }
        }
      }
      for (const from of refs)
        edges.push({
          from,
          to: name,
          effect: "verify",
          reason: "The package fragment declares this built-in connector.",
        });
    }
  }
  return edges;
}
