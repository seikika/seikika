import { resolve } from "node:path";
import { openFgaEdition, standalone } from "../../lib/report-edition.mjs";

export function GET() {
  // Astro moves this module into separate prerender chunks for stable and next.
  // Both builds run from the site package.
  const root = resolve("../..");
  return new Response(standalone(openFgaEdition(root), root), {
    headers: { "Content-Type": "text/html; charset=utf-8" },
  });
}
