// Record the sources of an embedded UI build, so that Cargo can say when the build is out of date
// (crates/seikika-api/build.rs). The build script of npm/ui and npm/report-ui ends with
// `node ../../scripts/embedded-sources.mjs PACKAGE...`, naming the npm packages it bundles.
// A build with SEIKIKA_UI_EXTENSIONS records the same sources: nothing says later that it had one.
import { createHash } from "node:crypto";
import { globSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
// The lockfile stands for the dependencies. A package.json also changes with each release's version.
const inputs = ["src/**/*.*", "*.mjs", "tsconfig.json", "scripts/{assets,embed}.mjs", "fixtures/starter-empty.json"];
const patterns = process.argv.slice(2).flatMap(name => inputs.map(input => `npm/${name}/${input}`));
const files = globSync(["pnpm-lock.yaml", ...patterns], { cwd: root }).filter(file => !file.endsWith(".test.mjs")).sort();
/** @param {string} file */
const digest = file => createHash("sha256").update(readFileSync(root + file)).digest("hex");
// sha256sum's own format: `sha256sum --check npm/ui/.embedded-sources` reads it too.
writeFileSync(".embedded-sources", files.map(file => `${digest(file)}  ${file}\n`).join(""));
