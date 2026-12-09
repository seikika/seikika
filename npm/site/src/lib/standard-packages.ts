// Read the same manifests that seikika install resolves. Keep the optional-null
// case distinct from a missing default, which means the input is required.
import { globSync, readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { basename, dirname, join } from 'node:path';
import { parse } from 'yaml';
import { REPO_ROOT } from './cli-describe';
import { profiles } from '../data/package-profiles';
import { channel, releaseTag, sourceRevision, stable } from './release';

interface Parameter {
  type: string;
  description: string;
  default?: unknown;
  tighten?: 'lower' | 'higher';
  /** Set when the parameter is retired: what to use instead. It still validates until the next major version. */
  deprecated?: string;
}
interface Manifest {
  name: string;
  version: string;
  parameters?: Record<string, Parameter>;
}

const manifests = new Map<string, Manifest>();
for (const file of globSync('packages/*/seikika-package.yaml', { cwd: REPO_ROOT }).sort()) {
  const id = basename(dirname(file));
  const manifest: Manifest = parse(readFileSync(join(REPO_ROOT, file), 'utf8'));
  if (manifest.name !== id || !profiles[id]) throw new Error(`Missing package profile or unexpected manifest name: ${id}`);
  manifests.set(id, manifest);
}
for (const id of Object.keys(profiles)) {
  if (!manifests.has(id)) throw new Error(`Missing manifest for package profile: ${id}`);
}

export function standardPackage(id: string) {
  const manifest = channel === 'stable' && stable.packages.includes(id)
    ? parse(execFileSync('git', ['show', `${sourceRevision}:packages/${id}/seikika-package.yaml`],
      { cwd: REPO_ROOT, encoding: 'utf8' })) as Manifest
    : manifests.get(id);
  if (!manifest) throw new Error(`Unknown standards package: ${id}`);
  return { manifest, profile: profiles[id] };
}

export const packageRevision = channel === 'stable' ? releaseTag : sourceRevision;
export const packageSource = (id: string) => `https://github.com/seikika/seikika/tree/${packageRevision}/packages/${id}`;
