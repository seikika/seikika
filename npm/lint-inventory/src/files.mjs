// File helpers: bounded reads and a directory walk that skips installed and generated trees.
import fs from 'node:fs';
import path from 'node:path';

const SKIP = new Set(['node_modules', '.git', 'dist', 'build', 'coverage', '.next', '.turbo', '.fleet', '.seikika']);
const MAX_BYTES = 1 << 20;

export function read(file) {
  try {
    const stat = fs.statSync(file);
    if (!stat.isFile() || stat.size > MAX_BYTES) return null;
    return fs.readFileSync(file, 'utf8');
  } catch {
    return null;
  }
}

export function readJson(file) {
  const text = read(file);
  if (text === null) return null;
  try {
    return JSON.parse(text);
  } catch {
    return undefined; // present but unparseable
  }
}

export function exists(file) {
  try {
    return fs.statSync(file).isFile();
  } catch {
    return false;
  }
}

/** Every file below `root` whose base name satisfies `match`, as sorted relative POSIX paths. */
export function walk(root, match, skip = SKIP) {
  const out = [];
  const visit = (dir) => {
    let entries;
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      if (entry.isDirectory()) {
        if (!skip.has(entry.name)) visit(path.join(dir, entry.name));
      } else if (entry.isFile() && match(entry.name)) {
        out.push(toPosix(path.relative(root, path.join(dir, entry.name))));
      }
    }
  };
  visit(root);
  return out.sort();
}

export function toPosix(p) {
  return p.split(path.sep).join('/');
}

/** Directories from `rel` up to the root (""), nearest first. */
export function ancestors(rel) {
  const parts = rel === '.' || rel === '' ? [] : rel.split('/');
  const out = [];
  for (let i = parts.length; i >= 0; i--) out.push(parts.slice(0, i).join('/'));
  return out;
}

export function join(...parts) {
  return parts.filter((p) => p !== '' && p !== '.').join('/') || '.';
}

/** Whether `file` (relative) lies under directory `dir` (relative; "" or "." is the root). */
export function under(file, dir) {
  return dir === '' || dir === '.' || file === dir || file.startsWith(`${dir}/`);
}
