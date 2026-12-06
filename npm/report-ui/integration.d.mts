import type { AstroIntegration } from "astro";

/** Files and routes for publishing one static Seikika report snapshot. */
interface SeikikaReportOptions {
  /** Path or file URL for `report.json` from `seikika report -o web`. Strings resolve from the working directory. */
  data: string | URL;
  /** Astro route pattern where the report is mounted. Defaults to `/report`. */
  path?: string;
  /** Additional Astro route patterns that serve the same snapshot. Defaults to an empty list. */
  aliases?: string[];
  /** Local JS or TS module with a default export of CatalogExtension[]. Bundled into the client. */
  extensions?: string | URL;
  /** Path or file URL for an Astro document layout that accepts `title` and renders the default slot. */
  layout?: string | URL;
  /**
   * How report addresses look. `hash` (the default) builds one page and keeps the route after `#`,
   * as in `/report/#catalog/Crate`. `path` builds a small page for every route, as in
   * `/report/catalog/Crate/`, loads the snapshot once from `<path>/data.json`, and turns each alias
   * into a page that forwards to `path`. Choose `path` only for a host that serves those pages.
   */
  routing?: "hash" | "path";
}

/** Installs the client-side catalog registration module for a custom Astro portal entry point.
 * The report integration already supplies it. Pass a file URL or an absolute local module path. */
export function catalogExtensions(file?: string | URL): AstroIntegration;

/**
 * Mounts a Seikika report snapshot in an Astro site.
 *
 * Add the returned integration to `astro.config.mjs`. The integration adds Astro's Vue
 * renderer if the site has none. It reads the snapshot when rendering the report and
 * embeds it in the page, or with `routing: "path"` publishes it beside the pages, so every
 * reader of the report can inspect the full snapshot.
 *
 * @param options - Snapshot location, report routes, and optional document layout.
 * @throws TypeError if `data` is missing, a URL is not a valid local file URL, or `routing` is unknown.
 *
 * @example
 * ```js
 * import { defineConfig } from "astro/config";
 * import seikikaReport from "@seikika/astro-report";
 *
 * export default defineConfig({
 *   integrations: [seikikaReport({ data: new URL("./report.json", import.meta.url) })],
 * });
 * ```
 */
export default function seikikaReport(options: SeikikaReportOptions): AstroIntegration;
