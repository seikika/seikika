// File listings with contents kept by hash, in the form that both arms write and compare.mjs reads.

import { createHash } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const byPath = (a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0);

export class Contents {
  constructor(directory) {
    this.directory = directory;
    mkdirSync(directory, { recursive: true });
  }

  entry(path, executable, content) {
    const sha256 = createHash("sha256").update(content).digest("hex");
    const target = join(this.directory, sha256);
    if (!existsSync(target)) {
      const partial = `${target}.${process.env.CASE_KEY ?? "0"}`;
      writeFileSync(partial, content);
      renameSync(partial, target);
    }
    return { path, mode: executable ? "755" : "644", sha256, bytes: content.length };
  }

  /** Every file under a directory, without its git metadata. */
  tree(root) {
    const out = [];
    const visit = (relative) => {
      for (const name of readdirSync(join(root, relative))) {
        const path = relative ? `${relative}/${name}` : name;
        if (name === ".git") continue;
        const stat = lstatSync(join(root, path));
        if (stat.isSymbolicLink()) out.push({ path, link: readlinkSync(join(root, path)) });
        else if (stat.isDirectory()) visit(path);
        else if (stat.isFile()) out.push(this.entry(path, (stat.mode & 0o111) !== 0, readFileSync(join(root, path))));
      }
    };
    if (existsSync(root)) visit("");
    return out.sort(byPath);
  }
}
