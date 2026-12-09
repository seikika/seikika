import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { readChangesets } from "@changesets/read";

const releaseDir = import.meta.dirname;

function write(path: string, text: string) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
}

function normalize(
  changesets: {
    id: string;
    summary: string;
    releases: { name: string; type: string }[];
  }[],
) {
  return changesets
    .map((changeset) => ({
      id: changeset.id,
      summary: changeset.summary,
      releases: changeset.releases.map((release) => ({
        name: release.name,
        type: release.type,
      })),
    }))
    .sort((a, b) => a.id.localeCompare(b.id));
}

test("staged changesets mirror the collapsed plan, including dependency-impact", async () => {
  const work = mkdtempSync(join(tmpdir(), "seikika-mirror-"));
  const root = join(work, "repo");
  const dump = join(work, "stage");
  try {
    await mirrorCollapsedPlan(work, root, dump);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

async function mirrorCollapsedPlan(work: string, root: string, dump: string) {
  write(
    join(root, "Cargo.toml"),
    '[workspace]\nmembers = []\nresolver = "2"\n\n[workspace.package]\nversion = "0.3.0"\nedition = "2021"\n',
  );
  write(
    join(root, "packages/alpha/seikika-package.yaml"),
    "apiVersion: seikika.com/package/v0\nname: alpha\nversion: 0.3.0\ndescription: alpha\nfragments: []\n",
  );
  write(
    join(root, "packages/beta/seikika-package.yaml"),
    "apiVersion: seikika.com/package/v0\nname: beta\nversion: 0.3.0\ndescription: beta\nfragments: []\n",
  );
  const plugins = [
    "plugins/operator/plugin.json",
    "plugins/operator/.claude-plugin/plugin.json",
    "plugins/operator/.cursor-plugin/plugin.json",
  ];
  const operator = { name: "operator", version: "0.2.9", license: "MIT" };
  for (const plugin of plugins)
    write(join(root, plugin), JSON.stringify(operator) + "\n");
  write(
    join(root, "actions/demo/action.yml"),
    "name: Demo\ndescription: Fixture\nruns: {using: composite, steps: [{run: echo demo, shell: bash}]}\n",
  );
  write(
    join(root, "package.json"),
    JSON.stringify({ name: "fixture", private: true, workspaces: ["modules/*"] }) +
      "\n",
  );
  write(
    join(root, "modules/core/package.json"),
    JSON.stringify({ name: "@fixture/core", version: "0.2.3" }) + "\n",
  );
  write(
    join(root, "modules/core/index.js"),
    "module.exports = require('./package.json').version;\n",
  );
  write(
    join(root, ".changeset/config.json"),
    JSON.stringify(
      {
        changelog: "CHANGELOG.md",
        includes: [
          { kind: "seikika-package", globs: ["packages/*/seikika-package.yaml"] },
          { kind: "action", globs: ["actions/*/action.yml"] },
          { kind: "npm", globs: ["modules/*/package.json"] },
        ],
        registry: {
          seikika: { kind: "cargo-workspace", path: "Cargo.toml" },
          operator: { kind: "plugin", path: plugins[0] },
        },
        releaseGraph: {
          edges: [
            {
              from: "alpha",
              to: "@fixture/core",
              effect: "patch",
              reason: "Needs the library.",
            },
          ],
        },
      },
      null,
      2,
    ) + "\n",
  );
  // Two portable aliases collapse to one seikika minor. The graph adds a
  // synthetic changeset the planner must keep as an object, not a re-read.
  write(
    join(root, ".changeset/aliases.md"),
    '---\n"actions/demo": patch\n"alpha": minor\n---\n\nship together\n',
  );
  write(
    join(work, "preload.mjs"),
    [
      "import { cpSync } from 'node:fs';",
      "import { register } from 'node:module';",
      "import { pathToFileURL } from 'node:url';",
      "globalThis[Symbol.for('seikika.stageDump')] = (stage) => {",
      "  cpSync(stage, process.env.SEIKIKA_STAGE_DUMP, { recursive: true });",
      "};",
      "await register(new URL('./hook.mjs', import.meta.url), {",
      "  parentURL: pathToFileURL(import.meta.url).href,",
      "});",
      "",
    ].join("\n"),
  );
  write(
    join(work, "hook.mjs"),
    [
      "const needle = 'await applyReleasePlan(';",
      "export async function load(url, context, nextLoad) {",
      "  const result = await nextLoad(url, context);",
      "  const source = result.source?.toString?.() ?? '';",
      "  if (!url.endsWith('/apply.ts') || !source.includes(needle)) return result;",
      "  return {",
      "    ...result,",
      "    source: source.replace(needle, 'globalThis[Symbol.for(\\'seikika.stageDump\\')]?.(stage); ' + needle),",
      "  };",
      "}",
      "",
    ].join("\n"),
  );
  execFileSync(
    "npm",
    ["install", "--package-lock-only", "--offline", "--ignore-scripts", "--no-audit", "--no-fund"],
    {
      cwd: root,
      env: { ...process.env, npm_config_cache: join(work, "cache") },
      stdio: "pipe",
    },
  );
  const stdout = execFileSync(
    process.execPath,
    ["--import", join(work, "preload.mjs"), join(releaseDir, "apply.ts"), "--root", root],
    {
      cwd: releaseDir,
      env: { ...process.env, SEIKIKA_STAGE_DUMP: dump },
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
  assert.match(stdout, /seikika 0\.3\.0 -> 0\.4\.0/);
  assert.match(stdout, /@fixture\/core 0\.2\.3 -> 0\.2\.4/);
  assert.equal(
    readFileSync(join(root, "Cargo.toml"), "utf8").includes('version = "0.4.0"'),
    true,
  );
  for (const name of ["alpha", "beta"]) {
    assert.match(
      readFileSync(join(root, "packages", name, "seikika-package.yaml"), "utf8"),
      /version: 0\.4\.0/,
    );
  }
  for (const plugin of plugins)
    assert.deepEqual(JSON.parse(readFileSync(join(root, plugin), "utf8")), {
      ...operator,
      version: "0.4.0",
    });
  assert.equal(
    JSON.parse(readFileSync(join(root, "modules/core/package.json"), "utf8")).version,
    "0.2.4",
  );
  assert.ok(existsSync(join(dump, ".changeset")), "stage snapshot missing");
  const stagedNames = readdirSync(join(dump, ".changeset"));
  let staged;
  try {
    staged = normalize(await readChangesets(dump));
  } catch (error) {
    const bodies = stagedNames.map(
      (name) => `--- ${name}\n${readFileSync(join(dump, ".changeset", name), "utf8")}`,
    );
    assert.fail(`re-read of staged changesets failed: ${error}\n${bodies.join("\n")}`);
  }
  assert.deepEqual(staged, [
    {
      id: "aliases",
      summary: "ship together",
      releases: [{ name: "seikika", type: "minor" }],
    },
    {
      id: "dependency-impact",
      summary:
        "Release dependency changes.\n- alpha -> @fixture/core (patch): Needs the library.",
      releases: [{ name: "@fixture/core", type: "patch" }],
    },
  ]);
}
