// A test-only resolve hook: the report's TypeScript modules import their siblings without an
// extension, as Vite resolves them; node needs the `.ts` spelled out.
export async function resolve(specifier, context, next) {
  if (/^\.{1,2}\//.test(specifier) && !/\.[cm]?[jt]s$|\.json$|\.vue$/.test(specifier)) {
    try { return await next(specifier + ".ts", context); } catch { /* not a TypeScript sibling */ }
  }
  return next(specifier, context);
}
