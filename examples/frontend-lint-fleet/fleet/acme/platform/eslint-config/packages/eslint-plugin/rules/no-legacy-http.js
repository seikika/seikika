// @acme/http carries auth refresh, tracing headers and retries. Direct axios and the retired
// @acme/legacy-http client skip them.
const RETIRED = new Map([
  ['axios', 'axios'],
  ['@acme/legacy-http', '@acme/legacy-http'],
]);

export default {
  meta: {
    type: 'problem',
    docs: {
      description: 'Use @acme/http for network requests',
      url: 'https://seikika.com/examples/frontend-lint-fleet/#org-rules',
    },
    schema: [],
    messages: {
      retired: "'{{source}}' bypasses auth refresh and tracing; import from '@acme/http'.",
    },
  },
  create(context) {
    return {
      ImportDeclaration(node) {
        const source = node.source.value;
        const root = typeof source === 'string' ? source.split('/').slice(0, source.startsWith('@') ? 2 : 1).join('/') : '';
        if (RETIRED.has(root)) {
          context.report({ node: node.source, messageId: 'retired', data: { source: root } });
        }
      },
    };
  },
};
