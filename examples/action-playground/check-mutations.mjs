// Compile a mutated copy of the production lifecycle with the unmodified WebAssembly host.
// An invalid edit, compiler failure, crash or unrelated failure cannot satisfy these checks.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'seikika-action-mutants-'));
const mutations = [
  ['decision', 'effects == current_effects', 'true', 'expired confirmation and changed approval'],
  ['decision', '(_, false) => Observation::Waiting', '(_, false) => Observation::Verified', 'database provisioning waits'],
  ['decision', '(false, _) => ChangeEvidence::AwaitMerge', '(false, _) => ChangeEvidence::CheckPostcondition', 'separate fix leave the proposal uncredited'],
  ['decision', '> TOKEN_TTL_SECS', '>= TOKEN_TTL_SECS', 'confirmation window includes exactly'],
  ['machine', 'self.approval.approvers.is_empty() || reviewed', 'true', 'unauthorized approval is journaled'],
  ['machine', 'self.record(at, "dispatched", None, None);', '', 'successful rollback records every transition'],
];
try {
  // The miniature workspace uses this checkout's versions of serde and serde_json.
  // Compile dependencies once; only the copied Rust sources change between runs.
  for (const file of ['Cargo.lock','rust-toolchain.toml']) cpSync(join(root,file),join(dir,file));
  cpSync(join(root,'Cargo.toml'),join(dir,'Cargo.toml'));
  const src = join(dir,'crates/seikika-exec/src');
  mkdirSync(src,{recursive:true});
  for (const crate of ['seikika-action-playground','seikika-expr']) {
    cpSync(join(root,'crates',crate),join(dir,'crates',crate),{recursive:true});
  }
  writeFileSync(join(dir,'crates/seikika-exec/Cargo.toml'),
    '[package]\nname="seikika-exec"\nversion.workspace=true\nedition.workspace=true\n[dependencies]\nserde.workspace=true\nserde_json.workspace=true\nseikika-expr.workspace=true\n');
  writeFileSync(join(src,'lib.rs'),'pub mod decision;\npub mod machine;\npub mod condition;\n');
  cpSync(join(root,'crates/seikika-exec/src/condition.rs'),join(src,'condition.rs'));
  for (const [module, from, to, testName] of mutations) {
    for (const name of ['decision','machine']) cpSync(join(root,'crates/seikika-exec/src',name+'.rs'),join(src,name+'.rs'));
    const path = join(src,module+'.rs');
    const original = readFileSync(path,'utf8');
    assert.equal(original.split(from).length,2,from);
    writeFileSync(path,original.replace(from,to));
    const target = join(dir,'target');
    execFileSync('cargo',['build','--offline','--quiet','--target-dir',target,'--target','wasm32-unknown-unknown','--profile','wasm','-p','seikika-action-playground'],{cwd:dir});
    const wasm = join(target,'wasm32-unknown-unknown/wasm/seikika_action_playground.wasm');
    const result = spawnSync(process.execPath,['examples/action-playground/scenarios.test.mjs'],{cwd:root,encoding:'utf8',
      env:{...process.env, SEIKIKA_TEST_ACTION_WASM:wasm}});
    assert.equal(result.status,1,result.stdout+result.stderr);
    assert.ok(result.stdout.split('\n').some(line=>line.includes(testName)&&/✖|not ok/.test(line)),result.stdout);
    console.log('Caught production mutation:',from);
  }
} finally { rmSync(dir,{recursive:true,force:true}); }
