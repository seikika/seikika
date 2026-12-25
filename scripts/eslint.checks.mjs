import js from "@eslint/js";
import globals from "globals";
import ts from "typescript-eslint";

export default [
  {
    files: ["scripts/*.{mjs,mts}"],
    linterOptions: {noInlineConfig: true},
    plugins: {"@typescript-eslint": ts.plugin},
    rules: {"@typescript-eslint/ban-ts-comment": "error"},
  },
  {
    files: ["scripts/*.mjs"],
    languageOptions: {globals: globals.node},
    rules: js.configs.recommended.rules,
  },
  {
    files: ["scripts/*.mts"],
    languageOptions: {globals: globals.node, parser: ts.parser},
    rules: {...js.configs.recommended.rules, "no-undef": "off", "no-unused-vars": "off",
      "@typescript-eslint/no-unused-vars": "error"},
  },
];
