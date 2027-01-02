import { defineConfig } from "astro/config";
import { catalogExtensions } from "@seikika/astro-report";
import vue from "@astrojs/vue";

// Keep Vue, the kit and the report together. The CLI reuses this chunk and its scoped CSS.
// Custom extensions need different graphs (lazy portal modules and a single offline script).
const extensions = process.env.SEIKIKA_UI_EXTENSIONS;
const report = {
  name: "report",
  test: /\/(?:npm\/(?:ui-kit|report-ui)\/src\/|npm\/ui\/src\/offline\.ts|node_modules\/)/,
};

export default defineConfig({
  integrations: [vue(), catalogExtensions(extensions)],
  vite: {
    build: extensions ? {} : { rolldownOptions: { output: { codeSplitting: { groups: [report] } } } },
    plugins: [{
      name: "portal-entry-imports",
      // Vite removes chunks that hold only CSS, and the imports of them, in this step. Look after it.
      generateBundle: { order: "post", handler(_, bundle) {
        const entries = Object.values(bundle).filter(chunk => chunk.type === "chunk" && chunk.isEntry && chunk.fileName.startsWith("assets/"));
        if (entries.length) this.emitFile({ type: "asset", fileName: "entry-imports.json",
          source: JSON.stringify(Object.fromEntries(entries.map(chunk => [chunk.fileName, chunk.imports]))),
        });
      } },
    }],
  },
  // scripts/assets.mjs completes this build and moves it to crates/seikika-api/ui-dist.
  outDir: "./dist",
  build: { assets: "assets", inlineStylesheets: "never" },
});
