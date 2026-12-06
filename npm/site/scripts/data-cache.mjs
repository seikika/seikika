// A cache for the site's data scripts (federation-data.mjs, connector-sandbox-data.mjs). Each one
// evaluates its inputs with a wasm engine and writes JSON under .generated/. When the sha256 of
// those inputs matches the last evaluation's, the script restores that evaluation's outputs instead
// of running it again; it still copies the wasm to public/.
//
// Entries live in npm/site/node_modules/.cache/seikika-site-data/<name>/, one per script, so they
// are never committed and a fresh install starts cold. To evaluate anyway, set
// SEIKIKA_SITE_CACHE=off or pass --no-cache. CI sets CI, which turns the cache off too, so every
// CI run checks the claims again.
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '../..');

/** Whether this run may reuse an earlier evaluation. */
export function cacheEnabled(argv = process.argv, env = process.env) {
  if (argv.includes('--no-cache')) return false;
  if (['off', '0', 'false'].includes(String(env.SEIKIKA_SITE_CACHE ?? '').toLowerCase())) return false;
  return !env.CI;
}

/**
 * The sha256 of `files` (absolute paths, hashed with their repository paths and bytes), `salt`
 * (any JSON value that changes the outputs) and the Node version.
 */
export function inputsKey(files, salt = null) {
  const hash = createHash('sha256');
  hash.update(JSON.stringify({ format: 1, node: process.version, salt }));
  for (const file of [...new Set(files)].sort()) {
    const bytes = readFileSync(file);
    hash.update(`\0${relative(repo, file)}\0${bytes.length}\0`);
    hash.update(bytes);
  }
  return hash.digest('hex');
}

/**
 * The cache entry for script `name`. `restore(key, outputs)` copies the stored outputs to their
 * paths and returns true when the entry was saved under `key`; `save(key, outputs)` stores them.
 * Outputs are absolute paths with distinct file names.
 */
export function dataCache(name) {
  const dir = join(site, 'node_modules/.cache/seikika-site-data', name);
  const keyFile = join(dir, 'key');
  return {
    restore(key, outputs) {
      if (!existsSync(keyFile) || readFileSync(keyFile, 'utf8') !== key) return false;
      if (!outputs.every((o) => existsSync(join(dir, basename(o))))) return false;
      for (const o of outputs) {
        mkdirSync(dirname(o), { recursive: true });
        copyFileSync(join(dir, basename(o)), o);
      }
      return true;
    },
    save(key, outputs) {
      // The key goes last, so an interrupted save leaves no entry rather than a wrong one.
      rmSync(dir, { recursive: true, force: true });
      mkdirSync(dir, { recursive: true });
      for (const o of outputs) copyFileSync(o, join(dir, basename(o)));
      writeFileSync(keyFile, key);
    },
  };
}
