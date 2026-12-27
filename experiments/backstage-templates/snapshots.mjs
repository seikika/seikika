// Serves repositories from local checkouts at pinned commits, through Backstage's own tar reader.
// It reads git objects, never the working tree, so what a template fetches is what GitHub would archive.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { Readable } from "node:stream";

const EMPTY_TREE = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

export class NeedsSource extends Error {
  constructor(url) {
    super(`needs-source: ${url}`);
    this.name = "NeedsSource";
    this.url = url;
  }
}

function git(directory, args) {
  return execFileSync("git", ["-c", "safe.directory=*", "-c", "protocol.allow=never", "-C", directory, ...args], {
    maxBuffer: 1 << 30,
    stdio: ["ignore", "pipe", "pipe"],
    env: { PATH: process.env.PATH, HOME: "/nonexistent", GIT_CONFIG_NOSYSTEM: "1", GIT_TERMINAL_PROMPT: "0", LC_ALL: "C" },
  });
}

export class Snapshots {
  constructor(root) {
    this.root = root;
    this.names = new Map();
    if (existsSync(root)) for (const name of readdirSync(root)) this.names.set(name.toLowerCase(), name);
    this.used = new Map();
    this.notes = [];
  }

  find(owner, repo) {
    const name = this.names.get(`${owner}__${repo}`.toLowerCase());
    const directory = name && join(this.root, name);
    return directory && existsSync(join(directory, ".done")) ? directory : undefined;
  }

  /** The type of a path in the snapshot: tree, blob or undefined. */
  type(directory, path) {
    if (!path) return "tree";
    try {
      return git(directory, ["cat-file", "-t", `${this.commit(directory)}:${path}`]).toString().trim();
    } catch (error) {
      // A path that the commit lacks, as opposed to an object that the checkout has not fetched.
      if (/does not exist|exists on disk, but not in|Not a valid object name/.test(error.stderr) && !/promisor|unable to read/.test(error.stderr)) return undefined;
      return "blob";
    }
  }

  commit(directory) {
    return git(directory, ["rev-parse", "HEAD"]).toString().trim();
  }

  record(url, directory, found) {
    this.used.set(url, { url, ...(directory ? { commit: this.commit(directory) } : {}), found });
  }

  archive(url, owner, repo, path) {
    const directory = this.find(owner, repo);
    if (!directory) throw new NeedsSource(url);
    const wanted = path.replace(/\/+$/, "");
    const found = this.type(directory, wanted) === "tree";
    const commit = this.commit(directory);
    const archive = (prefix, ...what) => git(directory, ["archive", "--format=tar", `--prefix=${prefix}`, ...what]);
    let tar;
    try {
      // Backstage extracts nothing, without an error, when the archive lacks the directory.
      if (!found) tar = archive("snapshot/", EMPTY_TREE);
      else if (!wanted) tar = archive("snapshot/", commit);
      else
        try {
          tar = archive("snapshot/", commit, "--", `:(literal)${wanted}`);
        } catch {
          // Git wants every object of a partial checkout for that form, and only the directory's for this one.
          // It then misses .gitattributes files above the directory, so note any.
          tar = archive(`snapshot/${wanted}/`, `${commit}:${wanted}`);
          const above = wanted.split("/").map((_, i, parts) => [...parts.slice(0, i), ".gitattributes"].join("/"));
          this.notes.push(...above.filter((p) => this.type(directory, p)).map((p) => `${p} was not applied to ${url}`));
        }
    } catch {
      throw new NeedsSource(url);
    }
    this.record(url, directory, found);
    return { stream: Readable.from([tar]), commit };
  }

  file(url, owner, repo, path) {
    const directory = this.find(owner, repo);
    if (!directory) throw new NeedsSource(url);
    const type = this.type(directory, path);
    if (type !== "blob") {
      this.record(url, directory, false);
      return undefined;
    }
    try {
      const content = git(directory, ["cat-file", "blob", `${this.commit(directory)}:${path}`]);
      this.record(url, directory, true);
      return content;
    } catch {
      throw new NeedsSource(url);
    }
  }
}
