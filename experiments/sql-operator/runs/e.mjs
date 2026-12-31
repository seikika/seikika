import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const query = `
  SELECT DISTINCT p.path AS subject,
         (p.approved = 1 AND f.path IS NOT NULL) AS passed
  FROM byo.policy AS p
  LEFT JOIN workspace.files AS f ON f.path = p.path
`;

try {
  const { stdout } = await promisify(execFile)('./seikika', [
    'sql', '--workspace', 'repo', '--source', 'policy=source.json', query,
  ], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const { ok, incomplete, rows } = JSON.parse(stdout);
  if (!ok || incomplete !== false || !Array.isArray(rows) || !rows.length) {
    process.exitCode = 2;
  } else {
    process.exitCode = rows.every(row => row.passed === 1) ? 0 : 1;
    console.log(JSON.stringify(rows));
  }
} catch {
  process.exitCode = 2;
}
