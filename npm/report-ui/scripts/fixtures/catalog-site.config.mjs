import { defineConfig } from "astro/config";
import seikikaReport from "../../integration.mjs";

export default defineConfig({
  outDir: process.env.CATALOG_TEST_SITE,
  integrations: [seikikaReport({
    data: process.env.CATALOG_TEST_SNAPSHOT,
    path: "/catalog-demo",
    extensions: process.env.CATALOG_TEST_EXTENSIONS || undefined,
  })],
});
