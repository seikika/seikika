// Import Acme libraries from their public entry points. Deep paths into src/ or dist/ break on
// every release because they are not part of the library's contract. Named imports are fixed
// automatically (`eslint --fix`): every public component is exported from the entry point.
const LIBRARIES = ['@acme/ui', '@acme/http', '@acme/tokens', '@acme/icons'];

export default {
  meta: {
    type: 'problem',
    fixable: 'code',
    docs: {
      description: 'Import Acme libraries only through their public entry points',
      url: 'https://seikika.com/examples/frontend-lint-fleet/#org-rules',
    },
    schema: [],
    messages: {
      deep: "Import from '{{library}}' instead of '{{source}}'; deep paths are not part of its contract.",
    },
  },
  create(context) {
    function check(node) {
      const source = node.source && node.source.value;
      if (typeof source !== 'string') return;
      const library = LIBRARIES.find((name) => source.startsWith(`${name}/`));
      if (!library) return;
      const rest = source.slice(library.length + 1);
      if (!/^(src|dist|lib|esm|cjs)(\/|$)/.test(rest)) return;
      const named = node.type === 'ImportDeclaration' && node.specifiers.length > 0 && node.specifiers.every((s) => s.type === 'ImportSpecifier');
      context.report({
        node: node.source,
        messageId: 'deep',
        data: { library, source },
        fix: named ? (fixer) => fixer.replaceText(node.source, `'${library}'`) : null,
      });
    }
    return { ImportDeclaration: check, ExportNamedDeclaration: check, ExportAllDeclaration: check };
  },
};
