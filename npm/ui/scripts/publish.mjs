// Put a finished build where the Rust crates embed it. Cargo may be compiling them meanwhile, so the
// old files stay until the new ones are complete, and a build with the same content changes nothing.
import { readdir, readFile, rename, rm } from "node:fs/promises";
import { join } from "node:path";

async function contents(directory) {
  const entries = await readdir(directory, { recursive: true, withFileTypes: true }).catch((error) => {
    if (error.code === "ENOENT") return [];
    throw error;
  });
  const files = entries.filter((entry) => entry.isFile()).map((entry) => join(entry.parentPath, entry.name));
  return new Map(await Promise.all(files.map(async (file) => [file.slice(directory.length), await readFile(file)])));
}

/** Move the directory `built` to `target`. Returns false if `target` already had the same files. */
export async function publish(built, target) {
  const [next, now] = await Promise.all([contents(built), contents(target)]);
  if (next.size === now.size && [...next].every(([name, bytes]) => now.get(name)?.equals(bytes))) {
    await rm(built, { recursive: true });
    return false;
  }
  const old = target + ".old";
  await rm(old, { recursive: true, force: true });
  await rename(target, old).catch((error) => {
    if (error.code !== "ENOENT") throw error;
  });
  await rename(built, target);
  await rm(old, { recursive: true, force: true });
  return true;
}
