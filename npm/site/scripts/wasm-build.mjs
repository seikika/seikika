// Build one of the workspace's wasm crates for the site, and say how to fix a missing target.
//
// The site's data scripts (federation-data.mjs, connector-sandbox-data.mjs) compile a crate for
// wasm32-unknown-unknown. Without that rustup target, cargo fails deep in a dependency with
// "can't find crate for `core`", which does not name the fix, so check for it first.
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

export const WASM_TARGET = 'wasm32-unknown-unknown';
export const ADD_TARGET = `rustup target add ${WASM_TARGET}`;

// The installed targets, or null when rustup is not on PATH or cannot answer: cargo then reports
// for itself, so this check never fails a build that cargo could finish.
function installedTargets(cwd) {
  try {
    return execFileSync('rustup', ['target', 'list', '--installed'],
      { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })
      .split('\n').map((line) => line.trim()).filter(Boolean);
  } catch {
    return null;
  }
}

// Build `crate` with the `wasm` profile and return the path of its .wasm file. `envVar` names the
// variable that skips the build with an already built file.
export function buildWasm(repo, crate, envVar) {
  const targets = installedTargets(repo);
  if (targets && !targets.includes(WASM_TARGET)) {
    console.error(`${crate} builds for ${WASM_TARGET}, which this Rust toolchain does not have.`);
    console.error(`Run \`${ADD_TARGET}\` from the repository root, or set ${envVar} to a built .wasm.`);
    process.exit(2);
  }
  execFileSync('cargo', ['build', '--locked', '-p', crate, '--target', WASM_TARGET, '--profile', 'wasm'],
    { cwd: repo, stdio: 'inherit' });
  return join(repo, `target/${WASM_TARGET}/wasm/${crate.replaceAll('-', '_')}.wasm`);
}
