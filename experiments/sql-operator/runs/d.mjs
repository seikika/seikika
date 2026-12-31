import { execFileSync } from 'node:child_process';

const query = `
  SELECT p.path AS subject,
         p.approved = 1 AND f.path IS NOT NULL AS passed
  FROM byo.policy AS p
  LEFT JOIN (SELECT DISTINCT path FROM workspace.files) AS f
    ON p.path = f.path
`;

try {
  const output = execFileSync('./seikika', [
    'sql', '--workspace', 'repo', '--source', 'policy=source.json', query,
  ], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const { incomplete, rows } = JSON.parse(output);
  if (incomplete !== false || !Array.isArray(rows) || !rows.length) {
    process.exitCode = 2;
  } else {
    process.exitCode = rows.every(row => row.passed === 1) ? 0 : 1;
    console.log(JSON.stringify(rows));
  }
} catch {
  process.exitCode = 2;
}
