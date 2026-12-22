import js from "@eslint/js";
import globals from "globals";
import ts from "typescript-eslint";

export default [
  {
    files: ["scripts/check-browser-waits.mjs", "scripts/check-coupling.mjs"],
    languageOptions: {globals: globals.node},
    rules: js.configs.recommended.rules,
  },
  {
    files: ["scripts/check-browser-waits.test.mts"],
    languageOptions: {globals: globals.node, parser: ts.parser},
    plugins: {"@typescript-eslint": ts.plugin},
    rules: {...js.configs.recommended.rules, "no-undef": "off", "no-unused-vars": "off",
      "@typescript-eslint/no-unused-vars": "error"},
  },
];
