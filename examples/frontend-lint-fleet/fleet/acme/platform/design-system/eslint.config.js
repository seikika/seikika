import acme from '@acme/eslint-config';

export default [
  ...acme.recommended,
  ...acme.react,
  // @acme/ui implements the components the rule recommends.
  { files: ['packages/ui/**'], rules: { '@acme/prefer-ui-components': 'off' } },
];
