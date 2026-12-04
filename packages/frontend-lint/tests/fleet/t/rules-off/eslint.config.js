import acme from '@acme/eslint-config';

export default [...acme.recommended, { rules: { '@acme/no-legacy-http': 'off' } }];
