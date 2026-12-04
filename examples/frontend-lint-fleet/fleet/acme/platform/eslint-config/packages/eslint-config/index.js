// @acme/eslint-config: the front-end platform team's shared flat configs.
//   import acme from '@acme/eslint-config';
//   export default [...acme.recommended, ...acme.react];
import js from '@eslint/js';
import globals from 'globals';
import acme from '@acme/eslint-plugin';

const orgRules = {
  '@acme/no-deep-imports': 'error',
  '@acme/no-legacy-http': 'error',
  '@acme/prefer-ui-components': 'warn',
};

const recommended = [
  { ignores: ['dist/**', 'build/**', 'coverage/**', '.next/**'] },
  js.configs.recommended,
  {
    languageOptions: { globals: { ...globals.browser }, ecmaVersion: 'latest', sourceType: 'module' },
    plugins: { '@acme': acme },
    rules: orgRules,
  },
];

const react = [
  {
    files: ['**/*.{jsx,tsx}'],
    languageOptions: { parserOptions: { ecmaFeatures: { jsx: true } } },
  },
];

export default { recommended, react, orgRules, plugin: acme };
