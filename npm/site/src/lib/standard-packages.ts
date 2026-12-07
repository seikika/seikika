// Read the same manifests that seikika install resolves. Keep the optional-null
// case distinct from a missing default, which means the input is required.
import { globSync, readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { parse } from 'yaml';
import { REPO_ROOT } from './cli-describe';
import { profiles } from '../data/package-profiles';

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
  const manifest = manifests.get(id);
  if (!manifest) throw new Error(`Unknown standards package: ${id}`);
  return { manifest, profile: profiles[id] };
}

// The package artifacts documented in this edition, independently of site-only changes.
const packagePins: Record<string, string> = {
  'capability-coverage': '305e05a85a35e3ebef1b4312a2ff061b72fb9b5f',
  sarif: 'v0.4.0',
  'release-retrospective': '60d88356b624bd5909f5182f51ea82e53182210a',
  // Not in a release yet: document the branch it is built on.
  languages: 'main',
  backstage: 'main',
};
export const packageRevision = (id: string) => packagePins[id] ?? '7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf';
export const packageSource = (id: string) => `https://github.com/seikika/seikika/tree/${packageRevision(id)}/packages/${id}`;
