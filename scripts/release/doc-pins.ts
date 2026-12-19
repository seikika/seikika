// Refresh worked examples in source, so copied Markdown and published HTML agree.
// Preview first. This is never run by the version writer or a renderer.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import semver from "semver";

type Pin = { version: string; sha: string };

export function refresh(text: string, from: Pin, to: Pin) {
  const active = new RegExp(
    "(github:seikika/seikika/[\\w/-]+@v?|github\\.com/seikika/seikika/(?:tree|blob|releases/tag)/v" +
    "|ghcr\\.io/seikika/seikika:|\\bSeikika(?:\\]\\(/start/install/\\))? v?|seikika-version: \"" +
    "|(?:checkout -q --detach|tag) v|[Tt]he |from the v|\\x60@|\\x60v|\\[v?)" +
    "(\\d+\\.\\d+\\.\\d+)(?![\\w+-]|\\.\\d)", "g",
  );
  const minor = (pin: Pin) => pin.version.split(".").slice(0, 2).join(".");
  const compatibility = /\bseikika: "(\d+\.\d+)"/g;
  return text.split("\n").map(line => {
    if (/uses: seikika\/seikika\/actions\//.test(line) &&
        /# v(\d+\.\d+\.\d+)\s*$/.exec(line)?.[1] === from.version) {
      if (!line.includes("@" + from.sha + " # v" + from.version)) throw Error("Action pin disagrees with tag");
      return line.replace("@" + from.sha + " # v" + from.version, "@" + to.sha + " # v" + to.version);
    }
    const updated = line.replace(compatibility, (match, version) =>
      version === minor(from) ? 'seikika: "' + minor(to) + '"' : match);
    return updated.replace(active, (match, prefix: string, version: string, offset: number) => {
      if (version !== from.version) return match;
      const suffix = updated.slice(offset + match.length);
      if (prefix.toLowerCase() === "the " && !/^ (CLI|release tag|host|source)\b/.test(suffix)) return match;
      if (prefix.startsWith("[") && !/^ (release|message schema|source)\b/.test(suffix)) return match;
      if (prefix.startsWith("\x60") && !suffix.startsWith("\x60")) return match;
      return prefix + to.version;
    });
  }).join("\n");
}

if (import.meta.main) {
  const [from, to, mode, ...extra] = process.argv.slice(2);
  if (![from, to].every(v => /^\d+\.\d+\.\d+$/.test(v) && semver.valid(v)) ||
      !semver.lt(from, to) || extra.length || (mode && mode !== "--write"))
    throw Error("usage: node scripts/release/doc-pins.ts OLD NEW [--write]");
  const git = (...args: string[]) => execFileSync("git", args, { encoding: "utf8" }).trim();
  const pin = (version: string) => ({ version, sha: git("rev-parse", "--verify", "refs/tags/v" + version + "^{commit}") });
  const before = pin(from), after = pin(to);
  git("merge-base", "--is-ancestor", before.sha, after.sha);
  git("merge-base", "--is-ancestor", after.sha, "HEAD");
  const edits = new Map<string, string>();
  const docs = "npm/site/src/content/docs/";
  for (const file of git("ls-files", "--", ...["authors", "operators", "packages", "reference"].map(d => docs + d)).split("\n")) {
    if (!/\.mdx?$/.test(file)) continue;
    const text = readFileSync(file, "utf8");
    let next = refresh(text, before, after);
    if (file === docs + "packages/sarif.md")
      next = next.replace('      version: "' + from + '"', '      version: "' + to + '"');
    if (next !== text) edits.set(file, next);
  }
  for (const [file, text] of edits) {
    console.log(file);
    if (mode) writeFileSync(file, text);
  }
}
