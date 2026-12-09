// Work in a temporary source tree. A successful compile followed by the named failing
// behavioral test demonstrates that the playground's evidence depends on production rules.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'seikika-action-mutants-'));
const src = 'crates/seikika-exec/src/decision.rs';
const wrapper = 'examples/action-playground/rules.rs';
const original = readFileSync(join(root, src), 'utf8');
const mutations = [
  ['effects == current_effects', 'true', 'expired confirmation and changed approval'],
  ['(_, false) => Observation::Waiting', '(_, false) => Observation::Verified', 'database provisioning waits'],
  ['(false, _) => ChangeEvidence::AwaitMerge', '(false, _) => ChangeEvidence::CheckPostcondition', 'separate fix leave the proposal uncredited'],
  ['> TOKEN_TTL_SECS', '>= TOKEN_TTL_SECS', 'confirmation window includes exactly'],
];
try {
  mkdirSync(join(dir, 'crates/seikika-exec/src'), { recursive: true });
  mkdirSync(join(dir, 'examples/action-playground'), { recursive: true });
  cpSync(join(root, wrapper), join(dir, wrapper));
  for (const [from, to, testName] of mutations) {
    assert.ok(original.includes(from), from);
    writeFileSync(join(dir, src), original.replace(from, to));
    const wasm = join(dir, 'rules.wasm');
    execFileSync('rustc', ['--edition=2024', '--crate-type=cdylib', '--target=wasm32-unknown-unknown',
      '-Awarnings', join(dir, wrapper), '-o', wasm], { cwd: root });
    const result = spawnSync(process.execPath, ['examples/action-playground/scenarios.test.mjs'],
      { cwd: root, encoding: 'utf8', env: { ...process.env, SEIKIKA_TEST_ACTION_WASM: wasm } });
    assert.equal(result.status, 1, result.stdout + result.stderr);
    assert.ok(result.stdout.split('\n').some(line => line.includes(testName) && /✖|not ok/.test(line)), result.stdout);
    console.log('Caught production rule mutation:', from);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
