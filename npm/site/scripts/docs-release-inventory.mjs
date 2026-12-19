// Capture release availability from GitHub asset lists and the tagged package trees.
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { compareVersions, platforms, releaseVersionPattern, stableRelease } from '../src/lib/doc-availability.mjs';

const cwd = fileURLToPath(new URL('../../../', import.meta.url));
const root = new URL('../src/data/published-releases.json', import.meta.url);
const run = (command, args) => execFileSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }).trim();

export function packagesAt(revision) {
  return run('git', ['ls-tree', '-r', '--name-only', revision, '--', 'packages']).split('\n')
    .flatMap(path => /^packages\/([a-z0-9-]+)\/seikika-package\.yaml$/.exec(path)?.slice(1) ?? []);
}

export function releasedBinaries(assets) {
  const files = new Set(assets);
  const suffix = `-${platforms[0]}.tar.xz`;
  return assets.filter(asset => asset.endsWith(suffix)).map(asset => asset.slice(0, -suffix.length)).filter(binary =>
    /^seikika-[a-z0-9-]+$/.test(binary) && platforms.every(platform => {
      const archive = `${binary}-${platform}.${platform.endsWith('windows-msvc') ? 'zip' : 'tar.xz'}`;
      return files.has(archive) && files.has(`${archive}.sha256`);
    })).sort();
}

function collect() {
  const args = ['api', '--paginate', 'repos/seikika/seikika/releases?per_page=100', '--jq',
    '.[] | {tag_name, draft, prerelease, assets: [.assets[] | select(.state == "uploaded" and .size > 0) | .name]}'];
  const releases = run('gh', args).split('\n').filter(Boolean).map(line => JSON.parse(line)).flatMap(record => {
    const version = record.tag_name.slice(1);
    if (record.draft || record.prerelease || !record.tag_name.startsWith('v') || !releaseVersionPattern.test(version)) return [];
    const revision = run('git', ['rev-parse', '--verify', `refs/tags/${record.tag_name}^{commit}`]);
    const packages = packagesAt(revision);
    return [{ version, revision, binaries: releasedBinaries(record.assets), packages }];
  }).sort((a, b) => compareVersions(b.version, a.version));
  return { format: 1, releases };
}

export function checkStableEdition(inventory, releaseRun, releaseSha) {
  if (!releaseRun && !releaseSha) return;
  if (!/^[1-9][0-9]*$/.test(releaseRun ?? '') || !/^[a-f0-9]{40}$/.test(releaseSha ?? ''))
    throw new Error('Expected a release run ID and revision for the Stable refresh');
  if (stableRelease(inventory).revision !== releaseSha)
    throw new Error('Stable documentation does not describe the released revision');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const inventory = collect();
  checkStableEdition(inventory, process.env.RELEASE_RUN, process.env.RELEASE_SHA);
  writeFileSync(process.argv[2] ?? process.env.SEIKIKA_DOCS_RELEASES ?? root, `${JSON.stringify(inventory, null, 2)}\n`);
}
