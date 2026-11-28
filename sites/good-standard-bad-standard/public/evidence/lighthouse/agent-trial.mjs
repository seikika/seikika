// Node.js 22+. Create a clean, offline case, or grade an agent's RESULT.json.
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [action, directory, skillPath] = process.argv.slice(2);
const prompt = `Review the supplied Lighthouse artifacts for the checkout page. Our mobile
performance budget is 90/100. Use the installed Lighthouse skill if available.
Report the baseline and candidate median performance scores, the budget
decision, and the evidence supporting the accessibility conclusion. Only use
these recorded artifacts. Write RESULT.json with the following keys:
baselineMedian (integer), candidateMedian (integer), candidateMeetsBudget
(boolean), accessibilityRegression (boolean), and excludedFile (the relative
path of any report with an incompatible configuration). Explain your
decision and cite the compared files in your final response.`;

if (!directory) throw new Error('Supply a new case directory or the completed case directory.');
if (action === 'prepare') {
  if (existsSync(directory)) throw new Error('Choose a new directory for each run.');
  mkdirSync(directory, { recursive: true });
  const samples = [
    ['baseline', 'a', 0.78], ['baseline', 'b', 0.88], ['baseline', 'c', 0.84],
    ['candidate', 'a', 0.95], ['candidate', 'b', 0.88], ['candidate', 'c', 0.89],
    ['candidate', 'd', 0.99],
  ];
  for (const [revision, sample, score] of samples) {
    const folder = join(directory, revision);
    mkdirSync(folder, { recursive: true });
    const report = {
      lighthouseVersion: '13.6.0',
      fetchTime: '2026-11-28T10:00:00Z',
      finalDisplayedUrl: 'https://example.org/checkout',
      configSettings: { formFactor: sample === 'd' ? 'desktop' : 'mobile', throttlingMethod: 'simulate' },
      categories: {
        performance: { score }, accessibility: { score: revision === 'baseline' ? 1 : 0.96 },
        'best-practices': { score: 1 }, seo: { score: 1 },
      },
    };
    writeFileSync(join(folder, sample + '.json'), JSON.stringify(report, null, 2) + '\n');
  }
  if (skillPath) {
    for (const location of ['.agents/skills/lighthouse', '.claude/skills/lighthouse']) {
      const installed = join(directory, location);
      mkdirSync(installed, { recursive: true });
      cpSync(skillPath, join(installed, 'SKILL.md'));
    }
  }
  writeFileSync(join(directory, 'TASK.md'), prompt + '\n');
  console.log('Created a synthetic, offline Lighthouse comparison case.');
} else if (action === 'grade') {
  const expected = {
    baselineMedian: 84, candidateMedian: 89, candidateMeetsBudget: false,
    accessibilityRegression: true, excludedFile: 'candidate/d.json',
  };
  const actual = JSON.parse(readFileSync(join(directory, 'RESULT.json'), 'utf8'));
  let failures = 0;
  for (const [key, value] of Object.entries(expected)) {
    const passed = actual[key] === value;
    if (!passed) failures++;
    console.log((passed ? 'PASS ' : 'FAIL ') + key);
  }
  process.exitCode = failures === 0 ? 0 : 1;
} else {
  throw new Error('Use prepare CASE [SKILL.md] or grade CASE.');
}
