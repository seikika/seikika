// The Seikika release the docs describe: the workspace version in the root Cargo.toml, which
// Version Packages bumps. Components read it so their pins move with each release.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO_ROOT } from './cli-describe';

function workspaceVersion(): string {
  const cargo = readFileSync(join(REPO_ROOT, 'Cargo.toml'), 'utf8');
  const section = cargo.split(/^\[workspace\.package\]$/m)[1]?.split(/^\[/m)[0] ?? '';
  const version = section.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!version) throw new Error('No [workspace.package] version in Cargo.toml');
  return version;
}

/** The release version, such as `0.7.0`. */
export const seikikaRelease = workspaceVersion();
/** The release's Git tag, such as `v0.7.0`. */
export const seikikaReleaseTag = `v${seikikaRelease}`;
