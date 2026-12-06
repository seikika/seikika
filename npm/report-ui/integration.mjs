import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { isAbsolute, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import catalogExtensionsPlugin from "./catalog-plugin.mjs";
import { trimSlashes } from "./src/lib/slashes.mjs";
import vue from "@astrojs/vue";

const entry = fileURLToPath(new URL("./src/report.astro", import.meta.url));
const routeEntry = fileURLToPath(new URL("./src/report-route.astro", import.meta.url));
const dataEntry = fileURLToPath(new URL("./src/report-data.mjs", import.meta.url));
const aliasEntry = fileURLToPath(new URL("./src/report-alias.astro", import.meta.url));
const defaultLayout = fileURLToPath(new URL("./src/layouts/DefaultLayout.astro", import.meta.url));
const virtual = "virtual:seikika-report";

export function catalogExtensions(file) {
  return {
    name: "seikika-catalog-extensions",
    hooks: {
      "astro:config:setup": ({ updateConfig }) => updateConfig({ vite: { plugins: [catalogExtensionsPlugin(file)] } }),
    },
  };
}

export default function seikikaReport({ data, path = "/report", aliases = [], layout, extensions, routing = "hash" } = {}) {
  if (!data) throw new TypeError("seikikaReport requires a report JSON file");
  if (routing !== "hash" && routing !== "path") throw new TypeError('seikikaReport routing must be "hash" or "path"');
  const localPath = (file) => file instanceof URL ? fileURLToPath(file) : isAbsolute(file) ? file : resolve(file);
  const dataFile = localPath(data);
  const layoutFile = layout ? localPath(layout) : defaultLayout;
  const routes = [...new Set([path, ...aliases])];
  const reportPath = trimSlashes(path);

  return {
    name: "@seikika/astro-report",
    hooks: {
      "astro:config:setup": ({ config, injectRoute, updateConfig }) => {
        if (routing === "path") {
          // A page per route, one shared data file, and the aliases forward to the report (D01M8X6TNQA34YD06YRCKPH2WYX).
          injectRoute({ pattern: reportPath + "/[...route]", entrypoint: routeEntry });
          injectRoute({ pattern: reportPath + "/data.json", entrypoint: dataEntry });
          for (const alias of routes.filter(pattern => pattern !== path)) injectRoute({ pattern: alias, entrypoint: aliasEntry });
        } else {
          for (const pattern of routes) injectRoute({ pattern, entrypoint: entry });
        }
        const integrations = config.integrations.some(integration => integration.name === "@astrojs/vue") ? [] : [vue()];
        updateConfig({
          integrations,
          vite: {
            resolve: { alias: {
              "@astrojs/vue/client.js": fileURLToPath(import.meta.resolve("@astrojs/vue/client.js")),
              "@astrojs/vue/server.js": fileURLToPath(import.meta.resolve("@astrojs/vue/server.js")),
            } },
            plugins: [catalogExtensionsPlugin(extensions), {
              name: "seikika-report-options",
              resolveId(id) { if (id === virtual) return "\0" + virtual; },
              load(id) {
                if (id !== "\0" + virtual) return;
                this.addWatchFile(dataFile);
                // The data file's address carries its content hash, so a new snapshot is never read from a stale cache.
                const dataVersion = createHash("sha256").update(readFileSync(dataFile)).digest("hex").slice(0, 12);
                return "export { default as Layout } from " + JSON.stringify(layoutFile) +
                  "; export const dataFile = " + JSON.stringify(dataFile) +
                  "; export const dataVersion = " + JSON.stringify(dataVersion) +
                  "; export const reportPath = " + JSON.stringify(reportPath) + ";";
              },
            }],
          },
        });
      },
    },
  };
}
