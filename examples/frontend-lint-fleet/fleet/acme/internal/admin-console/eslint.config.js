import acme from '@acme/eslint-config';
import vue from 'eslint-plugin-vue';

export default [...acme.recommended, ...vue.configs['flat/recommended']];
