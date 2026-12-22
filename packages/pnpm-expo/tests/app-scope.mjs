// Exercise the package through a real portal and compare the package tool with its runner records.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import cases from "./app-scope.json" with { type: "json" };

const packageDir = fileURLToPath(new URL("../", import.meta.url));
const cli = resolve(process.env.SEIKIKA_BIN || join(packageDir, "../../target/debug/seikika"));
const env = { ...process.env, SEIKIKA_CONNECTORS_DIR: process.env.SEIKIKA_CONNECTORS_DIR || dirname(cli) };
const root = mkdtempSync(join(tmpdir(), "expo-scope-"));
try {
  const portal = join(root, ".seikika");
  mkdirSync(portal);
  cpSync(packageDir, join(portal, "package"), { recursive: true });
  for (const name of ["mobile", "tablet"]) {
    const app = join(root, "apps", name);
    mkdirSync(app, { recursive: true });
    writeFileSync(join(app, "app.json"), JSON.stringify({ expo: { name } }));
  }
  const report = () => JSON.parse(execFileSync(cli, ["report", portal, "-o", "json"],
    { cwd: root, env, encoding: "utf8" })).results["expo-app"];
  // Replay the historical matrix. The package now passes the selected glob to its command.
  for (const { packageGlob, connectorGlob: apps, entities } of cases) {
    const manifest = {
      apiVersion: "seikika.com/v1alpha1",
      portal: { name: "scope-test", title: "Expo scope", owner: "group:platform", seikika: "0.2" },
      include: [{ package: "./package", with: { expoAppGlobs: packageGlob, apps } }],
    };
    writeFileSync(join(portal, "seikika.yaml"), JSON.stringify(manifest));
    const run = (program, args) => execFileSync(program, args, { cwd: root, env, encoding: "utf8" })
      .trim().split("\n").map(line => JSON.parse(line))
      .map(({kind, externalId, data}) => ({kind, externalId, data}));
    const direct = run(process.execPath, [join(portal, "package/measure.mjs"), "--apps", apps]);
    const delivered = run(cli, ["connector", "records", "--portal", portal, "--name", "pnpm-expo"]);
    assert.deepEqual(delivered, direct);
    const observed = Object.keys(report()).sort();
    assert.deepEqual(observed, entities, JSON.stringify({ packageGlob, apps }));
    console.log(JSON.stringify({ packageGlob, apps, observed }));
  }
  // A real edit must change both the fact and the rule outcome without editing the portal.
  const mobile = "expo-app:apps/mobile";
  assert.equal(report()[mobile].level, "none");
  writeFileSync(join(root, "apps/mobile/package.json"), JSON.stringify({ dependencies: { expo: "^53.0.0" } }));
  assert.equal(report()[mobile].level, "bronze");
} finally {
  rmSync(root, { recursive: true, force: true });
}
