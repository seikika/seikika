import type { CatalogExtension, CatalogExtensionSource } from "@seikika/astro-report/extensions";

/** Where the portal serves an operator's modules. An address elsewhere is never loaded as code. */
const OWN = /^\/ui\/bundles\/[\w-]+\/[0-9a-f]+\/[\w@./-]+$/;

/** The components compiled into this portal, and those of the modules that its files name. */
export function allExtensions(builtIn: CatalogExtensionSource | undefined, modules: readonly string[],
  load: (address: string) => Promise<{ default?: unknown }> = address => import(/* @vite-ignore */ address)): CatalogExtensionSource | undefined {
  const own = modules.filter(address => OWN.test(address) && !address.includes("/."));
  if (!own.length) return builtIn;
  return async () => {
    const parts = await Promise.all([
      typeof builtIn === "function" ? builtIn() : builtIn ?? [],
      ...own.map(async address => {
        try {
          const found = (await load(address)).default;
          if (Array.isArray(found)) return found as CatalogExtension[];
          console.warn("The default export of a UI bundle must be an array of components:", address);
        } catch (error) {
          console.warn("Cannot load the UI bundle", address, error);
        }
        return [];
      }),
    ]);
    return parts.flat();
  };
}

/** What a page's address carries after `?`. */
export function pageQuery(hash: string): Record<string, string> {
  return Object.fromEntries(new URLSearchParams(hash.split("?").slice(1).join("?")));
}

/** Write a page's choices to its address without opening it again. */
export function keepQuery(name: string, query: Record<string, string>) {
  const text = new URLSearchParams(query).toString();
  history.replaceState(history.state, "", "#page/" + name + (text && "?" + text));
}
