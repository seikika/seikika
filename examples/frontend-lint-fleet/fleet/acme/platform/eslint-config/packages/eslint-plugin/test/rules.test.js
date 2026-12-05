// ESLint's RuleTester for the shared rules: `node --test` in this package. Without a global
// describe/it, RuleTester runs each case synchronously and throws on the first failure.
import test from 'node:test';
import { RuleTester } from 'eslint';
import plugin from '../index.js';

const tester = new RuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parserOptions: { ecmaFeatures: { jsx: true } } },
});

test('no-deep-imports', () => tester.run('no-deep-imports', plugin.rules['no-deep-imports'], {
  valid: ["import { Button } from '@acme/ui';", "import theme from '@acme/tokens/theme.css';", "import x from 'other/src/x';"],
  invalid: [
    {
      code: "import { Spinner } from '@acme/ui/src/spinner/Spinner';",
      output: "import { Spinner } from '@acme/ui';",
      errors: [{ messageId: 'deep' }],
    },
    { code: "import Field from '@acme/ui/dist/form';", output: null, errors: [{ messageId: 'deep' }] },
    { code: "export * from '@acme/http/lib/client';", output: null, errors: [{ messageId: 'deep' }] },
  ],
}));

test('no-legacy-http', () => tester.run('no-legacy-http', plugin.rules['no-legacy-http'], {
  valid: ["import { get } from '@acme/http';"],
  invalid: [
    { code: "import axios from 'axios';", errors: [{ messageId: 'retired' }] },
    { code: "import { request } from '@acme/legacy-http/client';", errors: [{ messageId: 'retired' }] },
  ],
}));

test('prefer-ui-components', () => tester.run('prefer-ui-components', plugin.rules['prefer-ui-components'], {
  valid: ['const a = <Button>ok</Button>;', 'const b = <span />;'],
  invalid: [{ code: 'const c = <button>ok</button>;', errors: [{ messageId: 'raw', data: { component: 'Button', element: 'button' } }] }],
}));
