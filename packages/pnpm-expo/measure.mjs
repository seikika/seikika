// Run from the consumer checkout. Never load its JS config or execute project code.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, posix } from 'node:path';

function read(file) {
  try { return readFileSync(file, 'utf8'); } catch { return ''; }
}

function manifest(file) {
  try { return JSON.parse(read(file)) ?? {}; } catch { return {}; }
}

const exists = file => statSync(file, { throwIfNoEntry: false })?.isFile() ?? false;
const string = value => typeof value === 'string' ? value.trim() : '';
const unique = values => [...new Set(values)].sort();
const record = (kind, data) => console.log(JSON.stringify({ type: 'record', kind, externalId: kind + ':' + data.path, data }));

function doctor(workflows, dir) {
  let fallback = '';
  for (const { text } of workflows) {
    if (!text.includes('expo-doctor')) continue;
    const pin = text.match(/expo-doctor@([0-9]+\.[0-9]+\.[0-9]+)/)?.[1] ?? '';
    if (dir === '.' || text.includes(dir)) return pin;
    fallback ||= pin;
  }
  return fallback;
}

function app(appConfig, workflows) {
  const path = posix.dirname(appConfig);
  const pkg = manifest(posix.join(path, 'package.json'));
  function version(name) {
    for (const field of ['dependencies', 'devDependencies', 'peerDependencies']) {
      const spec = pkg[field]?.[name];
      if (typeof spec === 'string') return spec.trim().replace(/^[~^=]+/, '');
    }
    return '';
  }
  const eas = posix.join(path, 'eas.json');
  const hasEas = exists(eas);
  const conflictingRootEas = hasEas && path !== '.' && exists('eas.json');
  const build = hasEas && manifest(eas).build;
  const metro = ['js', 'cjs', 'mjs', 'ts'].map(ext => posix.join(path, 'metro.config.' + ext)).find(exists);
  const doctorPin = doctor(workflows, path);
  const expoVersion = version('expo');
  return {
    path, name: string(pkg.name), hasExpoDep: Boolean(expoVersion), expoVersion,
    hasReact: Boolean(version('react')), hasReactNative: Boolean(version('react-native')),
    hasAppConfig: true, appConfig, hasEas, easPath: hasEas ? eas : '',
    conflictingRootEas, singleCanonicalEas: !conflictingRootEas,
    easProfiles: build && typeof build === 'object' && !Array.isArray(build) ? Object.keys(build).sort() : [],
    metroUsesExpoDefault: !metro || read(metro).includes('expo/metro-config'),
    doctorPinnedInCi: Boolean(doctorPin), doctorPin,
  };
}

function ranges(pkg) {
  const wildcardRanges = [], gitRanges = [];
  for (const key of ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies']) {
    for (const [name, spec] of Object.entries(pkg[key] ?? {})) {
      const s = string(spec);
      if (/^(workspace|file|link|portal):/.test(s)) continue;
      const shown = name + '@' + (typeof spec === 'string' ? spec : '');
      if (!s || /^latest$/i.test(s) || s.startsWith('>') || s.split(/[ |]/).some(part => /^(?:[~^=]*|.*\.)[xX*]$/.test(part))) {
        wildcardRanges.push(shown);
      }
      if (/^(git:|github:|gitlab:|bitbucket:|https?:\/\/)|git\+/.test(s)) gitRanges.push(shown);
    }
  }
  return { wildcardRanges: wildcardRanges.sort(), gitRanges: gitRanges.sort() };
}

function ci(workflows, engines) {
  const versions = [], sources = [];
  const add = (value, source) => {
    if (!value.includes('{{') && /^v*\d+(\.|$)/.test(value)) {
      versions.push(value);
      sources.push(source);
    }
  };
  let install = false, unlocked = false;
  for (const { path, text } of workflows) {
    for (const [, value] of text.matchAll(/node-version:\s*['"]?([^\s'"#]+)/g)) add(value, path + ' node-version=' + value);
    for (const [, file] of text.matchAll(/node-version-file:\s*['"]?([^\s'"#]+)/g)) {
      const value = read(file).split('\n')[0].trim();
      add(value, path + ' node-version-file=' + file + ' (' + value + ')');
    }
    install ||= /\bpnpm[ \t]+(ci|i|install)\b|\bnpm ci\b/.test(text);
    unlocked ||= /--no-frozen-lockfile\b/.test(text);
  }
  const floor = Number(engines.match(/>=\s*(\d+)/)?.[1] ?? 0);
  return {
    ciNodeVersions: unique(versions), ciNodeVersionSources: unique(sources),
    ciNodeSatisfiesEngines: versions.length > 0 && versions.every(v => Number(v.replace(/^v+/, '').split('.')[0]) >= floor),
    ciFrozenInstall: install && !unlocked,
  };
}

function workspace(workflows, hasExpoApps) {
  const pkg = manifest('package.json');
  const packageManager = string(pkg.packageManager);
  const packageManagerPinned = /^pnpm@\d+\.\d+\.\d+(\+sha\d+\.[0-9A-Za-z+/=]+)?$/.test(packageManager);
  const enginesNode = string(pkg.engines?.node);
  const signals = ci(workflows, enginesNode);
  const mise = read('mise.toml');
  const miseNode = mise.match(/^\s*node\s*=\s*["']([^"']+)["']/m)?.[1] ?? '';
  const misePnpm = mise.match(/^\s*pnpm\s*=\s*["']([^"']+)["']/m)?.[1] ?? '';
  const concrete = pin => pin.trim() && !/^(latest|lts|\*|stable|current)$/i.test(pin.trim());
  const miseConcrete = !mise.trim() || Boolean(concrete(miseNode) && concrete(misePnpm));
  const want = packageManager.slice(5).split('+')[0].split('.');
  const got = misePnpm.trim().replace(/^v+/, '').split('.');
  const miseMatchesPackageManager = packageManager.startsWith('pnpm@') &&
    (!misePnpm.trim() || (got.length >= 2 && got[0] === want[0] && got[1] === want[1]));
  let workspaceFile = pkg.workspaces && typeof pkg.workspaces === 'object' ? 'package.json#workspaces' : '';
  if (exists('pnpm-workspace.yaml')) workspaceFile = 'pnpm-workspace.yaml';
  const npmrc = read('.npmrc').match(/^\s*node-linker=([^#\n]*)/m);
  const linker = npmrc?.[1].trim() ?? read('pnpm-workspace.yaml').match(/^\s*nodeLinker:([^#\n]*)/m)?.[1].trim().replace(/^['"]+|['"]+$/g, '') ?? '';
  return {
    path: '.', hasWorkspaceFile: Boolean(workspaceFile), workspaceFile, packageManager, packageManagerPinned,
    rootLockfile: ['pnpm-lock.yaml', 'package-lock.json', 'npm-shrinkwrap.json', 'yarn.lock'].find(exists) ?? '',
    linker, linkerDeclared: Boolean(npmrc || linker), linkerHoisted: linker === 'hoisted',
    miseNode, misePnpm, miseConcrete, miseMatchesPackageManager, enginesNode, ...signals,
    toolchainAligned: packageManagerPinned && signals.ciNodeSatisfiesEngines && miseConcrete && miseMatchesPackageManager,
    ...ranges(pkg), hasExpoApps,
  };
}

const args = process.argv.slice(2);
if (args.length && (args.length !== 2 || args[0] !== '--apps')) throw new Error('Usage: node measure.mjs [--apps GLOB]');
const globs = [args[1] ?? 'apps/*/app.json'];
const dir = process.env.SEIKIKA_CONNECTORS_DIR;
const sibling = dir && join(dir, process.platform === 'win32' ? 'seikika-facts.exe' : 'seikika-facts');
const tool = sibling && existsSync(sibling) ? sibling : 'seikika-facts';
const { paths, matches } = JSON.parse(execFileSync(tool, ['select', '--json', JSON.stringify({ globs })],
  { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }));
const workflows = paths.filter(path => /^\.github\/workflows\/.*\.ya?ml$/.test(path)).map(path => ({ path, text: read(path) }));
for (const file of matches) record('expo-app', app(file, workflows));
record('js-workspace', workspace(workflows, matches.length > 0));
