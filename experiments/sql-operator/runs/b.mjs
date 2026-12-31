import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

function readPolicy() {
  const utf8 = new TextDecoder('utf-8', { fatal: true });
  const { incomplete, rows } = JSON.parse(utf8.decode(readFileSync('policy.json')));
  if (incomplete !== false || !Array.isArray(rows) || !rows.length) {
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

try {
  const rows = readPolicy();
  // Preserve filename bytes even when unrelated index entries contain invalid UTF-8.
  const files = execFileSync('git', ['-C', 'repo', 'ls-files', '-z'], {
    encoding: 'latin1',
    maxBuffer: Infinity,
  });
  const tracked = new Set(files.split('\0'));
  const results = rows.map(({ path, approved }) => ({
    subject: path,
    passed: Number(approved === 1 && tracked.has(Buffer.from(path).toString('latin1'))),
  }));
  console.log(JSON.stringify(results));
  process.exitCode = results.every(row => row.passed) ? 0 : 1;
} catch {
  process.exitCode = 2;
}
