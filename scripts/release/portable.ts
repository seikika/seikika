import { parse as toml } from "smol-toml";
import { isScalar, parseDocument } from "yaml";
import { pythonProject, stable } from "./registry.ts";

type Workspace = {
  package: { version: string };
  dependencies?: Record<
    string,
    string | { package?: string; version?: string; path?: string }
  >;
};
function workspace(text: string): Workspace {
  return toml(text).workspace as unknown as Workspace;
}
export const cargoVersion = (text: string) =>
  stable(workspace(text).package.version);

export function cargoEdit(text: string, version: string) {
  const before = workspace(text);
  const packageSection =
    /(^\[workspace\.package\][^\n]*\n)([\s\S]*?)(?=^[ \t]*\[|(?![\s\S]))/m;
  const versionLine = /^(\s*version\s*=\s*)(["'])[^"'\n]+\2/m;
  let edited = text.replace(
    packageSection,
    (_, header, body: string) =>
      header +
      body.replace(versionLine, (_line, prefix, q) => prefix + q + version + q),
  );
  const pins = Object.entries(before.dependencies ?? {}).filter(
    ([name, dep]) =>
      typeof dep === "object" &&
      (dep.package ?? name).startsWith("seikika-") &&
      dep.path?.startsWith("crates/") &&
      dep.version?.startsWith("="),
  );
  const depSection =
    /(^\[workspace\.dependencies\][^\n]*\n)([\s\S]*?)(?=^[ \t]*\[|(?![\s\S]))/m;
  edited = edited.replace(depSection, (_, header, body: string) => {
    for (const [name] of pins) {
      const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const line = new RegExp(
        "^([ \\t]*" +
          escaped +
          "[ \\t]*=[ \\t]*\\{[^}\\n]*?\\bversion[ \\t]*=[ \\t]*)([\"'])=[^\"'\\n]+\\2",
        "m",
      );
      body = body.replace(
        line,
        (_line, prefix, q) => prefix + q + "=" + version + q,
      );
    }
    return header + body;
  });
  if (cargoVersion(edited) !== version)
    throw Error("cannot update Cargo workspace version");
  const deps = workspace(edited).dependencies ?? {};
  for (const [name] of pins) {
    const dep = deps[name];
    if (typeof dep !== "object" || dep.version !== "=" + version)
      throw Error("cannot update Cargo workspace dependency pin " + name);
  }
  return edited;
}

export function yamlEdit(text: string, version: string) {
  const doc = parseDocument(text);
  const node = doc.get("version", true);
  if (doc.errors.length || !isScalar(node) || !node.range)
    throw Error("no version: scalar in package YAML");
  const [start, end] = node.range;
  const edited = text.slice(0, start) + version + text.slice(end);
  if (parseDocument(edited).get("version") !== version)
    throw Error("cannot update package YAML");
  return edited;
}

/** Preserve adjacent TOML comments and backend configuration when versioning a PEP 621 project. */
export function pythonEdit(text: string, version: string) {
  const section = /(^\[project\][^\n]*\n)([\s\S]*?)(?=^[ \t]*\[|(?![\s\S]))/m;
  const edited = text.replace(section, (_, header, body: string) =>
    header + body.replace(/^([ \t]*version\s*=\s*)(["'])[^"'\n]+\2/m,
      (_line, prefix, quote) => prefix + quote + version + quote));
  if (pythonProject(edited).version !== version)
    throw Error("cannot update static [project] version");
  return edited;
}
