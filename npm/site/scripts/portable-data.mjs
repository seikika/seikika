// All decisions published in the walkthrough come from the native verifier.
// Replay signed observations at build time. No upstream project runs in the browser.
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const out = join(root, 'npm/site/.generated');
const temp = mkdtempSync(join(tmpdir(), 'seikika-portable-'));
const run = (program, ...args) => execFileSync(program, args, { cwd: root, stdio: 'inherit' });
const verifier = process.env.SEIKIKA_VERIFY_BIN ?? join(root, 'target/verification/debug/seikika-verify');
try {
  if (!process.env.SEIKIKA_VERIFY_BIN) run('mise', '-C', 'verification', 'run', 'build');
  const trials = join(temp, 'reports');
  const evidence = 'verification/trial/evidence';
  run('python3', '-B', 'verification/trial/replay.py', verifier, evidence, trials);
  const scenarios = [
    ['health', 'One pass', 'Both selected suites meet this requirement.'],
    ['threshold-12', 'Twelve passes', 'Rust falls one pass short. All eleven selected tests passed. Check which tests the runner discovered.'],
    ['selection-xml', 'Missing count · XML', 'The Python XML report omits deselections. Missing evidence leaves this question open.'],
    ['selection-events', 'Full count · Events', 'The Python event log records 31,000 deselections. Those cases were outside the selected suite.'],
  ].map(([id, title, note]) => {
    const { clause, rows } = JSON.parse(readFileSync(join(trials, id + '.json'), 'utf8'));
    return { id, title, note, clause, rows };
  });
  mkdirSync(out, { recursive: true });
  run('python3', '-B', 'examples/github-org-federation/practices/build.py', out);
  writeFileSync(join(out, 'portable.json'), JSON.stringify(scenarios));
  run('python3', '-B', 'verification/guide', 'build', '--out', join(temp, 'handbook.html'));
  writeFileSync(join(out, 'handbook.html'), readFileSync(join(temp, 'handbook.html')));
} finally {
  rmSync(temp, { recursive: true, force: true });
}
