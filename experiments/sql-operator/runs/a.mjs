import { spawnSync } from 'node:child_process';

const sql = `
  SELECT DISTINCT p.path AS subject,
         CASE WHEN p.approved = 1 AND f.path IS NOT NULL THEN 1 ELSE 0 END AS passed
  FROM byo.policy AS p
  LEFT JOIN workspace.files AS f ON p.path = f.path
`;

const result = spawnSync('./seikika', [
  'sql', '--workspace', 'repo', '--source', 'policy=source.json', sql,
], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });

process.exitCode = 2;
if (!result.error && result.status === 0) {
  try {
    const { rows, incomplete } = JSON.parse(result.stdout);
    if (incomplete === false && Array.isArray(rows) && rows.length &&
        rows.every(({ subject, passed }) => typeof subject === 'string' &&
          subject.length && (passed === 0 || passed === 1))) {
      console.log(JSON.stringify(rows));
      process.exitCode = rows.some(row => row.passed === 0) ? 1 : 0;
    }
  } catch {
    // An unreadable CLI response leaves stdout empty and the exit code at 2.
  }
} else {
  console.error(result.error?.message ?? result.stderr);
}
