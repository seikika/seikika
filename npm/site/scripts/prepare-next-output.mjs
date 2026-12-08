import { globSync } from 'node:fs';
import { readFile, rm, writeFile } from 'node:fs/promises';
import { join, relative, sep } from 'node:path';

export async function prepareNextOutput(dir) {
  const files = globSync('**/*.html', { cwd: dir, withFileTypes: true }).filter(entry => entry.isFile())
    .map(entry => join(entry.parentPath, entry.name));
  const routes = new Set(files.map(file => relative(dir, file).split(sep).join('/'))
    .filter(file => file.endsWith('index.html')).map(file => '/' + file.slice(0, -'index.html'.length)));
  for (const file of files) {
    const original = await readFile(file, 'utf8');
    // Author root-relative links once. Rebase only anchors whose destination exists in Next.
    let updated = original.replace(/<a\s[^>]*>/g, anchor => {
      if (anchor.includes('data-docs-channel-switch')) return anchor;
      return anchor.replace(/\shref="(\/(?!\/)[^"]*)"/, (attribute, href) => {
        const route = href.split(/[?#]/, 1)[0];
        return routes.has(route.endsWith('/') ? route : `${route}/`) ? ` href="/next${href}"` : attribute;
      });
    });
    if (!updated.includes('name="robots"')) updated = updated.replace('</head>', '<meta name="robots" content="noindex"></head>');
    if (updated !== original) await writeFile(file, updated);
  }
  for (const entry of globSync('sitemap*.xml', { cwd: dir, withFileTypes: true })) {
    if (entry.isFile()) await rm(join(entry.parentPath, entry.name));
  }
}
