import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { lstatSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { isAbsolute, join, relative, resolve } from "node:path";
import { checkedPath, read } from "./registry.ts";

// Hash the path and content of every file. Deletions and renames change the result.
export function outputDigest(root: string, directory: string) {
  const path = resolve(root, directory);
  const rel = relative(root, path);
  if (
    !rel ||
    rel.startsWith("..") ||
    isAbsolute(directory) ||
    realpathSync(path) !== path
  )
    throw Error("invalid built output directory: " + directory);
  const hash = createHash("sha256");
  let count = 0;
  function visit(folder: string) {
    for (const file of readdirSync(join(path, folder)).sort()) {
      const name = folder ? folder + "/" + file : file;
      const full = join(path, name);
      const stat = lstatSync(full);
      if (stat.isDirectory()) visit(name);
      else if (stat.isFile()) {
        count++;
        hash
          .update(name)
          .update("\0")
          .update(createHash("sha256").update(readFileSync(full)).digest());
      } else throw Error("unexpected built output type: " + name);
    }
  }
  visit("");
  if (!count) throw Error("empty built output: " + directory);
  return hash.digest("hex");
}

export function compareOutputs(
  root: string,
  outputs: Record<string, string>,
  evidence?: string,
) {
  const path = checkedPath(root, ".changeset/output-digests.json");
  const previous = JSON.parse(read(path));
  const next: Record<string, string> = Object.create(null);
  const changed: string[] = [];
  if (
    JSON.stringify(Object.keys(previous).sort()) !==
    JSON.stringify(Object.keys(outputs).sort())
  )
    throw Error("output digest inventory differs from release graph");
  let supplied: Record<string, string> | undefined;
  if (evidence !== undefined) {
    const measured = JSON.parse(evidence);
    const head = execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: root,
      encoding: "utf8",
    }).trim();
    if (
      measured.source !== head ||
      !measured.digests ||
      JSON.stringify(Object.keys(measured.digests).sort()) !==
        JSON.stringify(Object.keys(outputs).sort())
    )
      throw Error(
        "output evidence source or inventory differs from the candidate",
      );
    supplied = measured.digests;
  }
  for (const name of Object.keys(outputs).sort()) {
    if (
      typeof previous[name] !== "string" ||
      !/^[a-f0-9]{64}$/.test(previous[name])
    )
      throw Error("invalid baseline digest for " + name);
    next[name] = supplied ? supplied[name] : outputDigest(root, outputs[name]);
    if (typeof next[name] !== "string" || !/^[a-f0-9]{64}$/.test(next[name]))
      throw Error("invalid measured output digest for " + name);
    if (previous[name] !== next[name]) changed.push(name);
  }
  return { path, next, changed };
}
