import { defineConfig } from "astro/config";
import seikikaReport from "./integration.mjs";

export default defineConfig({
  integrations: [seikikaReport({ data: new URL("./fixtures/starter-empty.json", import.meta.url), path: "/", extensions: process.env.SEIKIKA_UI_EXTENSIONS })],
  // The offline template embeds all styles, including styles of an optional client module.
  vite: { build: { cssCodeSplit: false, modulePreload: false } },
  build: { inlineStylesheets: "never" },
});
