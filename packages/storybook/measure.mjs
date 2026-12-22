// Read configuration as text without loading any of the project's modules.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, posix } from 'node:path';

function read(file) {
  try { return readFileSync(file, 'utf8'); } catch { return ''; }
}

function manifest(dir) {
  try { return JSON.parse(read(posix.join(dir, 'package.json'))) ?? {}; } catch { return {}; }
}

function version(pkg, name) {
  for (const section of ['dependencies', 'devDependencies', 'peerDependencies']) {
    const spec = pkg[section]?.[name];
    if (typeof spec === 'string') return spec.trim().replace(/^[~^=]+/, '');
  }
  return '';
}

function accessibility(dir) {
  return ['tsx', 'ts', 'jsx', 'js', 'mjs'].some(ext => {
    const preview = read(posix.join(dir, 'preview.' + ext));
    return preview.includes('a11y') && preview.includes('test:') && /(['"`])error\1/.test(preview);
  });
}

function project(configPath, paths, workflows) {
  const dir = posix.dirname(configPath);
  const path = posix.dirname(dir);
  const pkg = manifest(path);
  const main = read(configPath);
  const storybookVersion = version(pkg, 'storybook');
  const storyFileCount = paths.filter(file => (path === '.' || file.startsWith(path + '/')) &&
    posix.basename(file).includes('.stories.')).length;
  return {
    path, configPath, hasConfig: true, name: typeof pkg.name === 'string' ? pkg.name.trim() : '',
    storiesGlobDeclared: main.includes('stories:'), storyFileCount, hasStories: storyFileCount > 0,
    hasStorybookDep: Boolean(storybookVersion), storybookVersion,
    hasA11yAddon: Boolean(version(pkg, '@storybook/addon-a11y')) || main.includes('addon-a11y'),
    telemetryDisabled: /(?:disableTelemetry|"disableTelemetry"): ?true/.test(main),
    framework: main.match(/@storybook\/[a-zA-Z0-9_/-]+/g)?.find(name => !name.includes('addon')) ?? '',
    a11yFailsOnViolation: accessibility(dir),
    ciBuildsStorybook: workflows.some(text => /storybook:build|storybook build|build-storybook/.test(text)),
    ciTestsStories: workflows.some(text => /test:stories|test-storybook|test-runner/.test(text) ||
      (text.includes('playwright') && /storybook|stories\.spec/.test(text))),
  };
}

const args = process.argv.slice(2);
if (args.length && (args.length !== 2 || args[0] !== '--json')) throw new Error('Usage: node measure.mjs [--json CONFIG]');
const { storybooks: globs = ['**/.storybook/main.*'] } = JSON.parse(args[1] ?? '{}');
const dir = process.env.SEIKIKA_CONNECTORS_DIR;
const sibling = dir && join(dir, process.platform === 'win32' ? 'seikika-facts.exe' : 'seikika-facts');
const tool = sibling && existsSync(sibling) ? sibling : 'seikika-facts';
const { paths, matches } = JSON.parse(execFileSync(tool, ['select', '--json', JSON.stringify({ globs })],
  { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }));
const workflows = paths.filter(file => /^\.github\/workflows\/.*\.ya?ml$/.test(file)).map(file => read(file).toLowerCase());
for (const file of matches) {
  const data = project(file, paths, workflows);
  console.log(JSON.stringify({ type: 'record', kind: 'storybook', externalId: 'storybook:' + data.path, data }));
}
