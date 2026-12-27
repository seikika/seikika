#!/usr/bin/env node
// Runs the Backstage arm over a corpus, several cases at a time. Finished cases are kept, so an
// interrupted run continues. Each case has its own sandboxed process, memory limit and timeout.
//
//   node run.mjs --half dev --out DIR [--concurrency 4] [--status needs-source] [--force]

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values: args } = parseArgs({
  options: {
    corpus: { type: "string", default: "/tmp/tpl/data/corpus.json" },
    src: { type: "string", default: "/tmp/tpl/src" },
    engine: { type: "string", default: "/tmp/tpl/bsarm" },
    out: { type: "string", default: "/tmp/tpl/results/backstage" },
    half: { type: "string" },
    id: { type: "string", multiple: true },
    status: { type: "string", multiple: true },
    concurrency: { type: "string", default: "4" },
    seconds: { type: "string", default: "90" },
    megabytes: { type: "string", default: "2048" },
    "unknown-inputs": { type: "string", default: "reject" },
    force: { type: "boolean", default: false },
  },
});
if (!["dev", "held", "all"].includes(args.half)) throw new Error("name the half to run: --half dev, held or all");

const here = fileURLToPath(new URL(".", import.meta.url));
const out = resolve(args.out);
const cases = join(out, "cases");
mkdirSync(cases, { recursive: true });
mkdirSync(join(out, "contents"), { recursive: true });

const corpus = JSON.parse(readFileSync(args.corpus, "utf8"));
const chosen = corpus.filter((t) => (args.half === "all" || t.half === args.half) && (!args.id || args.id.includes(t.id)));
const file = (id, set) => join(cases, `${id}.${set}.json`);
const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const again = (path) => args.force || (args.status ?? []).includes(read(path).status);
const queue = chosen.flatMap(({ id }) => ["minimal", "full"].map((set) => ({ id, set })))
  .filter(({ id, set }) => !existsSync(file(id, set)) || again(file(id, set)));

function sandboxed({ id, set }) {
  return new Promise((done) => {
    rmSync(file(id, set), { force: true });
    const child = spawn("unshare", [
      "--map-root-user", "--net", "--mount", "--pid", "--fork", "--kill-child",
      join(here, "sandbox.sh"), out, homedir(), args.seconds, args.megabytes, process.execPath,
      join(here, "backstage-arm.mjs"), "--corpus", resolve(args.corpus), "--id", id, "--set", set,
      "--out", out, "--src", resolve(args.src), "--engine", resolve(args.engine),
      "--unknown-inputs", args["unknown-inputs"],
    ], { stdio: ["ignore", "ignore", "pipe"], cwd: "/" });
    let stderr = "";
    child.stderr.on("data", (d) => (stderr = (stderr + d).slice(-4000)));
    child.on("close", (code, signal) => {
      if (!existsSync(file(id, set))) {
        // No result is a fault of the harness or a limit, and is kept apart from Backstage's own failures.
        const { half, repo, ref, path, doc } = chosen.find((t) => t.id === id);
        writeFileSync(file(id, set), `${JSON.stringify({ id, set, half, repo, ref, path, doc, status: "harness", error: code === 124 || code === 137 ? `no result after ${args.seconds} seconds` : `exit ${code ?? signal}: ${stderr.trim()}`, steps: [], operations: [], workspace: [], output: null }, null, 1)}\n`);
      }
      done();
    });
  });
}

let finished = 0;
await Promise.all(Array.from({ length: Number(args.concurrency) }, async () => {
  for (let next = queue.shift(); next; next = queue.shift()) {
    await sandboxed(next);
    if (++finished % 50 === 0) console.log(`${finished} finished, ${queue.length} waiting`);
  }
}));

// Every URL that a case needed and no snapshot has. One made of sample inputs exists nowhere.
// The halves have a file each, so that nobody reads the held one by accident.
const needed = { dev: new Map(), held: new Map() };
const counts = {};
for (const name of readdirSync(cases).filter((n) => n.endsWith(".json"))) {
  const result = read(join(cases, name));
  const row = (counts[result.half] ??= {});
  row[`${result.set} ${result.status}`] = (row[`${result.set} ${result.status}`] ?? 0) + 1;
  const urls = needed[result.half];
  for (const url of result.missing ?? [])
    urls.set(url, { url, synthetic: /example\.com|[/=](acme|sample-[a-z0-9-]+)([/&]|$)/.test(url), cases: [...(urls.get(url)?.cases ?? []), `${result.id}.${result.set}`].sort() });
}
for (const [half, urls] of Object.entries(needed))
  writeFileSync(join(out, `needs-source.${half}.json`), `${JSON.stringify([...urls.values()].sort((a, b) => (a.url < b.url ? -1 : 1)), null, 1)}\n`);
console.log(JSON.stringify(counts, null, 1));
console.log(`URLs without a source: ${needed.dev.size} dev, ${needed.held.size} held`);
