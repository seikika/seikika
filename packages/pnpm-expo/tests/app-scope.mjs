// Exercise the package through a real portal with the Workspace connector scanning disk.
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
  for (const { packageGlob, connectorGlob, entities } of cases) {
    const manifest = {
      apiVersion: "seikika.com/v1alpha1",
      portal: { name: "scope-test", title: "Expo scope", owner: "group:platform", seikika: "0.2" },
      include: [{ package: "./package", with: { expoAppGlobs: packageGlob } }],
      connectors: [{
        name: "workspace", package: "builtin:workspace", runtime: "in-image",
        config: { root, crates: false, jsWorkspace: true, expoApps: [connectorGlob] },
        records: ["js-workspace", "expo-app"],
      }],
    };
    writeFileSync(join(portal, "seikika.yaml"), JSON.stringify(manifest));
    const result = execFileSync(cli, ["report", portal, "-o", "json"], { cwd: root, env, encoding: "utf8" });
    const observed = Object.keys(JSON.parse(result).results["expo-app"]).sort();
    assert.deepEqual(observed, entities, JSON.stringify({ packageGlob, connectorGlob }));
    console.log(JSON.stringify({ packageGlob, connectorGlob, observed }));
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
