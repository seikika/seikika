// Use @acme/ui components instead of raw interactive elements, so focus handling, theming and
// analytics stay consistent. Applies to JSX and to Vue templates parsed by vue-eslint-parser.
const REPLACEMENTS = { button: 'Button', select: 'Select', dialog: 'Dialog' };

export default {
  meta: {
    type: 'suggestion',
    docs: {
      description: 'Prefer @acme/ui components over raw interactive elements',
      url: 'https://seikika.com/examples/frontend-lint-fleet/#org-rules',
    },
    schema: [],
    messages: {
      raw: "Use <{{component}}> from '@acme/ui' instead of a raw <{{element}}>.",
    },
  },
  create(context) {
    function report(node, element) {
      const component = REPLACEMENTS[element];
      if (component) context.report({ node, messageId: 'raw', data: { component, element } });
    }
    const jsx = {
      JSXOpeningElement(node) {
        if (node.name.type === 'JSXIdentifier') report(node, node.name.name);
      },
    };
    const services = context.sourceCode.parserServices;
    if (services && typeof services.defineTemplateBodyVisitor === 'function') {
      return services.defineTemplateBodyVisitor(
        { VElement(node) { report(node.startTag, node.rawName); } },
        jsx,
      );
    }
    return jsx;
  },
};
