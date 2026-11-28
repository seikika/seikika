import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

// A build-owned module path is resolved by Vite. Snapshot data cannot select executable code.
export default function catalogExtensionsPlugin(file) {
  const id = "virtual:seikika-catalog-extensions";
  const entry = file instanceof URL ? fileURLToPath(file) : file && resolve(file);
  return {
    name: "seikika-catalog-extensions",
    resolveId(source) { if (source === id) return "\0" + id; },
    load(source) {
      if (source !== "\0" + id) return;
      if (!entry) return "export const loadExtensions = () => Promise.resolve([]);";
      return `export async function loadExtensions() {
        try { return (await import(${JSON.stringify(entry)})).default; }
        catch (error) { console.warn("Cannot load Seikika catalog extensions", error); return []; }
      }`;
    },
  };
}
