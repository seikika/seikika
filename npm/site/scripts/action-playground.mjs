// This dependency-free module compiles the same decision source used by the action runners.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
execFileSync('rustc', [
  '--edition=2024', '--crate-type=cdylib', '--target=wasm32-unknown-unknown',
  '-C', 'opt-level=s', '-C', 'strip=symbols', 'examples/action-playground/rules.rs',
  '-o', 'npm/site/public/action-playground/rules.wasm',
], { cwd: root, stdio: 'inherit' });
execFileSync(process.execPath, ['examples/action-playground/scenarios.test.mjs'],
  { cwd: root, stdio: 'inherit' });
