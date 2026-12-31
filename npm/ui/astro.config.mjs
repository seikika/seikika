import { defineConfig } from "astro/config";
import { catalogExtensions } from "@seikika/astro-report";
import vue from "@astrojs/vue";

export default defineConfig({
  integrations: [vue(), catalogExtensions(process.env.SEIKIKA_UI_EXTENSIONS)],
  vite: { plugins: [{
    name: "portal-entry-imports",
    // Vite removes chunks that hold only CSS, and the imports of them, in this step. Look after it.
    generateBundle: { order: "post", handler(_, bundle) {
      const entries = Object.values(bundle).filter(chunk => chunk.type === "chunk" && chunk.isEntry && chunk.fileName.startsWith("assets/"));
      if (entries.length) this.emitFile({ type: "asset", fileName: "entry-imports.json",
        source: JSON.stringify(Object.fromEntries(entries.map(chunk => [chunk.fileName, chunk.imports]))),
      });
    } },
  }] },
  // scripts/assets.mjs completes this build and moves it to crates/seikika-api/ui-dist.
  outDir: "./dist",
  build: { assets: "assets", inlineStylesheets: "never" },
});
