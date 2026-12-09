import { execFileSync, spawnSync } from 'node:child_process';
import { REPO_ROOT } from './cli-describe';
import { docsChannel, readInventory, stableRelease } from './doc-availability.mjs';

/** GitHub has published every starter archive for this release. */
export const inventory = readInventory();
export const stable = stableRelease(inventory);
export const channel = docsChannel();
export const releaseTag = `v${stable.version}`;
export const releaseUrl = `https://github.com/seikika/seikika/releases/tag/${releaseTag}`;
export const sourceRevision = channel === 'stable' ? stable.revision :
  execFileSync('git', ['rev-parse', 'HEAD'], { cwd: REPO_ROOT, encoding: 'utf8' }).trim();

/** Check whether the tagged source includes a file that records a shipped capability. */
export function releaseContains(path: string): boolean {
  return spawnSync('git', ['cat-file', '-e', `${stable.revision}:${path}`], { cwd: REPO_ROOT }).status === 0;
}
