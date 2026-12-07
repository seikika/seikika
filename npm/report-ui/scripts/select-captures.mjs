// The captures a capture script's arguments name: `node connector-captures.mjs github tokei`
// rewrites only those two screenshots. No arguments select every capture.
export function selectCaptures(captures, slugs) {
  if (slugs.length === 0) return captures;
  const known = new Set(captures.map(([slug]) => slug));
  const unknown = slugs.filter(slug => !known.has(slug));
  if (unknown.length > 0) {
    throw new Error(`No capture named ${unknown.join(', ')}. Known: ${[...known].join(', ')}`);
  }
  return captures.filter(([slug]) => slugs.includes(slug));
}
