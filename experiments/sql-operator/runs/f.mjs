import { isUtf8 } from 'node:buffer';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

function readPolicy() {
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const { rows, incomplete } = JSON.parse(decoder.decode(readFileSync('policy.json')));
  if (incomplete !== false || !Array.isArray(rows) || !rows.length) {
    throw new Error('Incomplete policy');
  }

  const seen = new Set();
  for (const { path, approved } of rows) {
    if (typeof path !== 'string' || !path || !path.isWellFormed() || seen.has(path) ||
        (approved !== 0 && approved !== 1)) {
      throw new Error('Invalid policy row');
    }
    seen.add(path);
  }
  return rows;
}

function trackedPaths() {
  const index = execFileSync('git', ['-C', 'repo', 'ls-files', '-z'], {
    env: { PATH: process.env.PATH, GIT_CEILING_DIRECTORIES: process.cwd() },
    maxBuffer: Infinity,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const paths = new Set();
  for (let start = 0; start < index.length;) {
    const end = index.indexOf(0, start);
    if (end < 0) throw new Error('Truncated Git output');
    const name = index.subarray(start, end);
    // Invalid UTF-8 Git names cannot match a policy path.
    if (isUtf8(name)) paths.add(name.toString('utf8'));
    start = end + 1;
  }
  return paths;
}

try {
  const rows = readPolicy();
  const tracked = trackedPaths();
  const results = rows.map(({ path, approved }) => ({
    subject: path,
    passed: Number(approved === 1 && tracked.has(path)),
  }));
  console.log(JSON.stringify(results));
  process.exitCode = results.every(row => row.passed) ? 0 : 1;
} catch {
  process.exitCode = 2;
}
