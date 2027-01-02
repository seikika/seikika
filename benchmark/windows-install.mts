// Node 24 in an x64 Visual Studio Developer PowerShell on windows-2025.
// One invocation per fresh runner. Preserve the output outside the checkout.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { cpus, release, totalmem } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [version, dest] = process.argv.slice(2);
assert.ok(["0.21.0", "0.22.0"].includes(version) && dest, "Pass a release and new work directory");
assert.equal(process.platform, "win32");
assert.equal(process.arch, "x64");
const cwd = resolve(dest);
const path = (name: string) => join(cwd, name);
const text = (cmd: string, ...args: string[]) =>
  execFileSync(cmd, args, { encoding: "utf8" }).trim();
const linker = text("where.exe", "link.exe").split(/\r?\n/)[0];
assert.match(linker, /[\\/]VC[\\/]Tools[\\/]MSVC[\\/].*[\\/]x64[\\/]link\.exe$/i);
const toolchain = text("rustc", "-vV");
assert.match(toolchain, /host: x86_64-pc-windows-msvc/);
mkdirSync(cwd);
mkdirSync(path("links"));
const wrapper = path("link.exe");
const src = fileURLToPath(new URL("./windows-link.rs", import.meta.url));
execFileSync("rustc", ["--edition=2024", src, "-o", wrapper]);
const env: NodeJS.ProcessEnv = {
  ...process.env, CARGO_HOME: path("cargo"), CARGO_TARGET_DIR: path("target"),
  CARGO_INCREMENTAL: "0", BENCH_TRACE: path("links"), BENCH_LINKER: linker,
  CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER: wrapper,
  RUSTUP_TOOLCHAIN: text("rustup", "show", "active-toolchain").split(" ")[0],
};
for (const key of ["CARGO_REGISTRY_TOKEN", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
  "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"]) delete env[key];
const start = performance.now();
const child = spawnSync("cargo", ["install", "--registry", "crates-io", "--version",
  "=" + version, "--root", path("install"), "--locked", "--timings", "seikika-cli"],
  { cwd, env, stdio: "inherit" });
const install_ms = performance.now() - start;
const links = readdirSync(path("links")).sort().map(file =>
  JSON.parse(readFileSync(join(path("links"), file), "utf8")));
const report = {
  version, install_ms, status: child.status, links, toolchain, node: process.version,
  os: release(), cpu: cpus()[0].model, cores: cpus().length, memory: totalmem(),
  linker_sha256: createHash("sha256").update(readFileSync(linker)).digest("hex"),
};
writeFileSync(path("install.json"), JSON.stringify(report, null, 2));
assert.equal(child.status, 0, child.error?.message);
assert.ok(links.length > 0, "No link measurements");
const bin = path("install/bin/seikika.exe");
assert.equal(text(bin, "--version"), "seikika " + version);
assert.ok(statSync(path("target/cargo-timings/cargo-timing.html")).size > 0);
writeFileSync(path("binary.json"), JSON.stringify({
  version, bytes: statSync(bin).size,
  sha256: createHash("sha256").update(readFileSync(bin)).digest("hex"),
}, null, 2));
