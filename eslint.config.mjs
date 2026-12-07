// ESLint for the npm workspace's maintained TypeScript, Vue and JavaScript (issue #487).
// `pnpm lint:js` runs it alone; `pnpm lint:files` runs it beside Stylelint and records
// per-file receipts for `.seikika/capabilities.json`. Violations that predate the linter are
// in eslint-suppressions.json; pay them down with `pnpm lint:js --prune-suppressions`.
import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import pluginVue from "eslint-plugin-vue";
import globals from "globals";
import tseslint from "typescript-eslint";

// The recommended Vue rules include whitespace and line-break layout. Templates here keep their
// own compact layout and no formatter owns it, so only the correctness and convention rules run.
const vueLayout = Object.fromEntries(Object.entries(pluginVue.rules)
  .filter(([, rule]) => rule.meta.type === "layout")
  .map(([name]) => [`vue/${name}`, "off"]));

// The Vue preset warns for its convention rules. A warning never fails CI and bulk suppressions
// record errors only, so every rule that runs is an error.
const error = level => level === "warn" || level === 1 ? "error" : level;
const asErrors = configs => configs.map(config => config.rules ? {
  ...config,
  rules: Object.fromEntries(Object.entries(config.rules).map(([name, level]) =>
    [name, Array.isArray(level) ? [error(level[0]), ...level.slice(1)] : error(level)])),
} : config);

export default defineConfig(
  {
    // The npm workspace only. Within it: build output, caches and generated data (each
    // package's .gitignore), and declarations.
    ignores: [
      "*", "!npm/",
      "**/node_modules/", "**/dist/", "**/.astro/",
      "npm/report-ui/storybook-static/", "npm/site/.generated/",
      "**/*.d.ts", "**/*.d.mts",
    ],
  },
  { files: ["npm/**/*.{js,mjs,ts,mts,vue}"] },
  js.configs.recommended,
  tseslint.configs.recommended,
  asErrors(pluginVue.configs["flat/recommended"]),
  {
    files: ["**/*.vue"],
    languageOptions: { parserOptions: { parser: tseslint.parser } },
    rules: vueLayout,
  },
  {
    // Scripts, configs and tests run in Node.
    languageOptions: { globals: globals.node },
  },
  {
    // Browser tests and probes also pass callbacks to the page.
    files: ["npm/*/scripts/**"],
    languageOptions: { globals: { ...globals.node, ...globals.browser } },
  },
  {
    // Components, stories and the Storybook preview run in the browser.
    files: ["npm/*/src/**", "npm/report-ui/stories/**", "npm/report-ui/.storybook/{manager,preview}.ts"],
    languageOptions: { globals: globals.browser },
  },
);
