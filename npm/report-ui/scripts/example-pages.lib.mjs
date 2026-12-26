// What an example page promises, read from its Markdown.

/** The arguments of each `seikika` command that a reader can run as written. */
export function commands(page) {
  return [...page.matchAll(/^```(?:sh|bash)\n([\s\S]*?)^```/gm)]
    .flatMap(([, block]) => block.replaceAll(/\\\n\s*/g, ' ').split('\n'))
    .filter(line => line.startsWith('seikika '))
    .map(line => line.split(/\s+/).slice(1));
}

/** Whether a command would read the portal of the directory it runs in, not the example's. */
export function unnamedPortal([, ...args]) {
  return !args.includes('--portal') && !args.some(arg => /^[\w.-]+\/[\w./-]+$/.test(arg));
}

/** The number of passing tests the page quotes. A page that pins a release tag quotes that release. */
export function promisedPasses(page) {
  if (/clone of the \[v\d/.test(page)) return undefined;
  return page.match(/`(\d+) passed, 0 failed`/)?.[1];
}

/** The labels a page prints in bold, with `**A → B**` read as two. */
export function labels(page) {
  const prose = page.replace(/^```[\s\S]*?^```/gm, '').replace(/`[^`]*`/g, code => code.replaceAll('*', ''));
  const bold = [...prose.matchAll(/\*\*([^*\n]+)\*\*/g)].flatMap(([, label]) => label.split(' → '));
  return [...new Set(bold)].filter(label => label !== 'Catalog');
}

/** The catalog entities a page names by ID, or by a title or last ID segment in bold or code. */
export function mentioned(page, entities) {
  const names = new Set([...page.matchAll(/\*\*([^*\n]+)\*\*|`([^`\n]+)`/g)]
    .flatMap(([, bold, code]) => (bold ?? code).split(' → ')).map(normalize));
  return Object.entries(entities)
    .filter(([id, entity]) => [id, id.split(/[:/]/).at(-1), id.split(/[:/.]/).at(-1), entity?.title, entity?.fields?.title, entity?.fields?.name]
      .some(name => typeof name === 'string' && names.has(normalize(name))))
    .map(([id]) => id);
}

/** Text without differences a reader does not see: case, quotes and spacing. */
export function normalize(text) {
  return text.replaceAll(/[‘’]/g, "'").replaceAll(/\s+/g, ' ').trim().toLowerCase();
}
