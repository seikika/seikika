// @acme/eslint-plugin: rules for Acme's private component and standard libraries.
// Each rule is an ordinary ESLint rule. ESLint runs it; so can Oxlint through `jsPlugins`.
import noDeepImports from './rules/no-deep-imports.js';
import preferUiComponents from './rules/prefer-ui-components.js';
import noLegacyHttp from './rules/no-legacy-http.js';

const plugin = {
  meta: { name: '@acme/eslint-plugin', version: '3.2.0' },
  rules: {
    'no-deep-imports': noDeepImports,
    'prefer-ui-components': preferUiComponents,
    'no-legacy-http': noLegacyHttp,
  },
};

export default plugin;
