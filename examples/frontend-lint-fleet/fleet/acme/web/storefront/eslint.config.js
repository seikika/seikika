import acme from '@acme/eslint-config';
import tseslint from 'typescript-eslint';

export default [
  ...acme.recommended,
  ...acme.react,
  ...tseslint.configs.recommended,
];
