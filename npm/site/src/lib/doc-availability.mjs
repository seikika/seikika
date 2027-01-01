import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const platforms = ['aarch64-apple-darwin', 'aarch64-unknown-linux-gnu', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu'];
export const starterTools = ['seikika-cli', 'seikika-connector-runner', 'seikika-connector-assessments'];
export const portInstallTools = [...starterTools, 'seikika-connector-port', 'seikika-surface-port', 'seikika-surface-backstage'];
const capabilities = {
  'backstage-takeover': ['cli:0.20.0', 'connector:backstage', 'surface:backstage', 'package:backstage'],
  'catalog-files': ['cli:0.20.0', 'connector:git-files'],
  'code-hosts': ['cli:0.21.0', 'connector:git-files'],
  'entity-documents': ['cli:0.20.0', 'connector:git-files'],
  'repository-templates': ['cli:0.20.0', 'connector:github'],
  'backstage-templates': ['cli:0.21.0', 'connector:github'],
  'portal-notifications': ['cli:0.20.0'],
  'browser-sign-in': ['cli:0.20.0'],
  'scim-provisioning': ['cli:0.21.0', 'connector:scim'],
  'reserved-kinds': ['cli:0.24.0'],
  'named-readers': ['cli:0.21.0'],
  'audit-log': ['cli:0.24.0'],
  'distributed-inputs': ['cli:0.15.0', 'connector:runner'],
  'several-instances': ['cli:0.20.0'],
  'portal-recovery': ['cli:0.20.0'],
  // The chart is published with the image of the release that first has it.
  'helm-chart': ['cli:0.21.0'],
  'expression-contract': ['cli:0.24.0'],
  'snapshot-checks': ['cli:0.20.0'],
  'sql-checks': ['cli:0.22.0'],
  'portable-observations': ['cli:0.13.0', 'connector:runner'],
  'backstage-federation': ['connector:backstage', 'surface:backstage', 'package:backstage'],
  'port-federation': ['connector:port', 'surface:port', 'package:port'],
};

export const releaseVersionPattern = /^\d+\.\d+\.\d+$/;

export function compareVersions(a, b) {
  return a.localeCompare(b, 'en', { numeric: true });
}

// `mise run docs:release-inventory` writes here, so a refresh leaves the tracked copy alone.
export const refreshedInventory = fileURLToPath(new URL('../../.generated/published-releases.json', import.meta.url));
const trackedInventory = fileURLToPath(new URL('../data/published-releases.json', import.meta.url));

// A refreshed copy that lacks the newest tracked release predates it, so the tracked copy wins.
export function inventoryFile(refreshed = refreshedInventory) {
  if (!existsSync(refreshed)) return trackedInventory;
  const { version } = stableRelease(readInventory(trackedInventory));
  return readInventory(refreshed).releases.some(release => release.version === version) ? refreshed : trackedInventory;
}

export function readInventory(file = process.env.SEIKIKA_DOCS_RELEASES) {
  const inventory = JSON.parse(readFileSync(file ? resolve(file) : inventoryFile(), 'utf8'));
  if (inventory.format !== 1 || !Array.isArray(inventory.releases)) throw new Error('Invalid documentation release inventory');
  for (const release of inventory.releases) {
    if (!releaseVersionPattern.test(release.version) || !/^[a-f0-9]{40}$/.test(release.revision) ||
        !Array.isArray(release.binaries) || !Array.isArray(release.packages)) {
      throw new Error('Invalid published documentation release');
    }
  }
  return inventory;
}

// Match the starter's Markdown source to the tools shipped in that release.
function installTools(version, tools) {
  if (!tools.includes('seikika-cli')) return tools;
  const checkout = compareVersions(version, '0.17.0') < 0 ? 'seikika-connector-workspace' : 'seikika-facts';
  return [...new Set([...tools, checkout])];
}

export function stableRelease(inventory) {
  const release = inventory.releases.filter(entry => installTools(entry.version, starterTools).every(tool => entry.binaries.includes(tool)))
    .sort((a, b) => compareVersions(b.version, a.version))[0];
  if (!release) throw new Error('No complete published release for the documented starter tools');
  return release;
}

export function requirements(id, explicit = []) {
  const [area, slug] = id.split('/');
  const family = slug && (area === 'connectors' ? 'connector' : area === 'packages' ? 'package' : undefined);
  const grouped = slug === 'port' || slug === 'backstage';
  const inherited = family ? [grouped ? `${slug}-federation` : `${family}:${slug}`] : [];
  const keys = [...new Set([...inherited, ...explicit])];
  for (const key of keys) {
    if (!Object.hasOwn(capabilities, key) && !/^(?:connector|surface|package):[a-z0-9][a-z0-9-]*$/.test(key)) {
      throw new Error(`Unknown documentation capability ${key} on ${id}`);
    }
  }
  return keys;
}

function supplies(release, key) {
  if (key === 'connector:workspace' && compareVersions(release.version, '0.17.0') >= 0) {
    return ['seikika-connector-runner', 'seikika-facts'].every(tool => release.binaries.includes(tool));
  }
  const [kind, name] = key.split(':');
  if (kind === 'cli') return release.binaries.includes('seikika-cli') && compareVersions(release.version, name) >= 0;
  return kind === 'package' ? release.packages.includes(name) : release.binaries.includes(`seikika-${kind}-${name}`);
}

export function releaseProvides(release, keys) {
  return keys.every(key => (capabilities[key] ?? [key]).every(item => supplies(release, item)));
}

export function introducedIn(inventory, keys) {
  if (keys.length === 0) return undefined;
  return inventory.releases.filter(release => releaseProvides(release, keys))
    .sort((a, b) => compareVersions(a.version, b.version))[0]?.version;
}

export function docsChannel(value = process.env.SEIKIKA_DOCS_CHANNEL ?? 'next') {
  if (value !== 'stable' && value !== 'next') throw new Error(`Unknown documentation channel: ${value}`);
  return value;
}

export function miseConfig(release, requested = starterTools) {
  const tools = installTools(release.version, requested);
  if (!releaseVersionPattern.test(release.version) || tools.some(tool => !release.binaries.includes(tool))) {
    throw new Error('The release does not contain all requested installation artifacts');
  }
  const name = tool => tool === 'seikika-cli' ? 'seikika' : tool;
  const aliases = tools.map(tool => `${name(tool)} = "github:seikika/seikika"`).join('\n');
  const pins = tools.map(tool => `${name(tool)} = { version = "${release.version}", matching = "${tool}-" }`).join('\n');
  return `[tool_alias]\n${aliases}\n\n[tools]\n${pins}\n`;
}
