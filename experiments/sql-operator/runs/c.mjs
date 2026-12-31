import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

function readPolicy() {
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const { incomplete, rows } = JSON.parse(decoder.decode(readFileSync('policy.json')));
  if (incomplete !== false || !Array.isArray(rows) || rows.length === 0) {
    throw new Error('Incomplete or invalid policy');
  }

  const seen = new Set();
  for (const { path, approved } of rows) {
    if (typeof path !== 'string' || !path || !path.isWellFormed() ||
        seen.has(path) || (approved !== 0 && approved !== 1)) {
      throw new Error('Invalid policy row');
    }
    seen.add(path);
  }
  return rows;
}

function check() {
  const rows = readPolicy();
  const files = execFileSync('git', ['-C', 'repo', 'ls-files', '-z'], {
    maxBuffer: Infinity,
  });
  // Latin-1 maps each byte to one character, preserving even non-UTF-8 Git names.
  const tracked = new Set(files.toString('latin1').split('\0'));
  return rows.map(({ path, approved }) => ({
    subject: path,
    passed: Number(approved === 1 && tracked.has(Buffer.from(path).toString('latin1'))),
  }));
}

try {
  const results = check();
  process.exitCode = results.some(row => !row.passed) ? 1 : 0;
  console.log(JSON.stringify(results));
} catch (error) {
  console.error(error.message);
  process.exitCode = 2;
}
