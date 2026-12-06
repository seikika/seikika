import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { outputDigest } from "./output-digests.ts";
import type { Settings } from "./registry.ts";

const config: Settings = JSON.parse(
  readFileSync(".changeset/config.json", "utf8"),
);
const digests = Object.fromEntries(
  Object.entries(config.releaseGraph?.outputs ?? {}).map(([name, path]) => [
    name,
    outputDigest(process.cwd(), path),
  ]),
);
const source = execFileSync("git", ["rev-parse", "HEAD"], {
  encoding: "utf8",
}).trim();
console.log("evidence=" + JSON.stringify({ source, digests }));
