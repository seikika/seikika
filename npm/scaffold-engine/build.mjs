// Bundle the engine into the crate that embeds it. The bundle is committed, so that building the
// connectors needs no Node. `--check` fails when it is not what the sources and the lockfile give.

import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const here = dirname(fileURLToPath(import.meta.url));
const target = join(here, "../../crates/seikika-scaffold/engine");
const { devDependencies } = JSON.parse(readFileSync(join(here, "package.json"), "utf8"));

const { outputFiles } = await build({
  absWorkingDir: here, entryPoints: ["src/engine.mjs"], bundle: true, write: false,
  format: "iife", platform: "browser", target: "es2023", legalComments: "none", minifySyntax: true, minifyWhitespace: true,
});

/** The licence of each package in the bundle, which must travel with it. */
function licences() {
  const resolve = createRequire(import.meta.url).resolve;
  return Object.keys(devDependencies).filter((name) => name !== "esbuild").map((name) => {
    let directory = dirname(resolve(name));
    while (JSON.parse(read(join(directory, "package.json")) ?? "{}").name !== name) directory = dirname(directory);
    const { version, license } = JSON.parse(read(join(directory, "package.json")));
    const text = read(join(directory, "LICENSE"));
    if (!text) throw new Error(`${name} ships no LICENSE file`);
    return `${name} ${version} (${license})\n\n${text.trim()}\n`;
  }).join("\n---\n\n");
}

function read(path) {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return undefined;
  }
}

const files = { "engine.js": outputFiles[0].text, "LICENSES.txt": licences() };
const stale = Object.entries(files).filter(([name, text]) => read(join(target, name)) !== text).map(([name]) => name);
if (process.argv.includes("--check")) {
  if (stale.length) {
    console.error(`stale in crates/seikika-scaffold/engine: ${stale.join(", ")}. Run pnpm --filter @seikika/scaffold-engine build`);
    process.exit(1);
  }
} else for (const name of stale) writeFileSync(join(target, name), files[name]);
