// Build the in-memory host against the portable part of the production execution crate.
import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = fileURLToPath(new URL('../../../', import.meta.url));
execFileSync('cargo', ['build','--locked','-p','seikika-action-playground',
  '--profile','wasm','--target','wasm32-unknown-unknown'], { cwd: root, stdio: 'inherit' });
copyFileSync(resolve(root, process.env.CARGO_TARGET_DIR ?? 'target',
  'wasm32-unknown-unknown/wasm/seikika_action_playground.wasm'),
  resolve(root,'npm/site/public/action-playground/rules.wasm'));
execFileSync(process.execPath, ['examples/action-playground/scenarios.test.mjs'], {cwd:root,stdio:'inherit'});
execFileSync(process.execPath, ['examples/action-playground/check-rollback-model.mjs'], {cwd:root,stdio:'inherit'});
