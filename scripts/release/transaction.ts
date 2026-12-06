import {
  chmodSync,
  existsSync,
  mkdtempSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

// All renames stay on the checkout filesystem. Restore originals in reverse order
// if installing a generated file or consuming a changeset fails.
export function install(
  root: string,
  edits: Map<string, string>,
  consumed: string[],
  rename = renameSync,
) {
  const temp = mkdtempSync(join(root, ".release-"));
  const backups: [string, string | undefined][] = [];
  const replacements = new Map<string, string>();
  try {
    for (const [path, content] of edits) {
      const next = join(temp, "new-" + replacements.size);
      writeFileSync(next, content);
      if (existsSync(path)) chmodSync(next, statSync(path).mode);
      replacements.set(path, next);
    }
    for (const path of [...edits.keys(), ...consumed]) {
      const old = existsSync(path)
        ? join(temp, "old-" + backups.length)
        : undefined;
      if (old) rename(path, old);
      backups.push([path, old]);
      const next = replacements.get(path);
      if (next) rename(next, path);
    }
  } catch (error) {
    for (const [path, old] of backups.reverse()) {
      if (old) rename(old, path);
      else rmSync(path, { force: true });
    }
    throw error;
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}
