/** The docs sandboxes' code editor: CodeMirror 6, themed with Starlight's colors so it follows the
 * site's light and dark themes. `CodeEditor.vue` loads this module after hydration, so a page pays
 * for it only when it has an editor. See docs/decisions for why CodeMirror rather than Monaco. */
import { EditorState, type Extension } from '@codemirror/state';
import {
  EditorView, drawSelection, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, keymap, lineNumbers,
} from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { HighlightStyle, bracketMatching, ensureSyntaxTree, indentOnInput, syntaxHighlighting } from '@codemirror/language';
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { highlightSelectionMatches, searchKeymap } from '@codemirror/search';
import { type Diagnostic, linter, lintGutter, lintKeymap, setDiagnostics } from '@codemirror/lint';
import { tags as t } from '@lezer/highlight';

export type Language = 'javascript' | 'yaml';

/** A problem found outside the editor, such as by an engine, at a 1-based line and column. */
export interface Problem { line: number; column?: number; message: string; severity?: 'error' | 'warning' | 'info' }

export interface Options {
  doc: string;
  language: Language;
  /** The editor's accessible name, or the id of the element that names it. */
  label?: string;
  labelledby?: string;
  id?: string;
  onChange(doc: string): void;
}

const theme = EditorView.theme({
  '&': {
    color: 'var(--sl-color-white)', backgroundColor: 'var(--sl-color-black)', fontSize: '.8rem',
    border: '1px solid var(--sl-color-gray-5)', borderRadius: '8px', height: 'var(--editor-height, 26rem)',
  },
  '&.cm-focused': { outline: '2px solid var(--sl-color-accent)', outlineOffset: '2px' },
  '.cm-scroller': { fontFamily: 'var(--__sl-font-mono, var(--sl-font-system-mono, ui-monospace, monospace))', lineHeight: '1.5', overflow: 'auto' },
  '.cm-content': { caretColor: 'var(--sl-color-white)', padding: '.5rem 0' },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--sl-color-white)' },
  '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection': {
    backgroundColor: 'color-mix(in srgb, var(--sl-color-accent) 30%, transparent)',
  },
  '.cm-gutters': { backgroundColor: 'var(--sl-color-black)', color: 'var(--sl-color-gray-3)', border: 'none', borderRight: '1px solid var(--sl-color-gray-5)' },
  '.cm-activeLine': { backgroundColor: 'color-mix(in srgb, var(--sl-color-gray-5) 35%, transparent)' },
  '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--sl-color-white)' },
  '&.cm-focused .cm-matchingBracket': { backgroundColor: 'color-mix(in srgb, var(--sl-color-accent) 25%, transparent)', outline: 'none' },
  '.cm-selectionMatch': { backgroundColor: 'color-mix(in srgb, var(--sl-color-accent) 15%, transparent)' },
  '.cm-panels': { backgroundColor: 'var(--sl-color-bg-nav)', color: 'var(--sl-color-white)' },
  '.cm-panels input, .cm-panels button': { font: 'inherit', fontSize: '.8rem', color: 'var(--sl-color-white)' },
  '.cm-tooltip': { backgroundColor: 'var(--sl-color-bg-nav)', color: 'var(--sl-color-white)', border: '1px solid var(--sl-color-gray-5)' },
});

// Token colors are CSS variables that CodeEditor.vue sets per theme from the brand palette.
const highlight = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.controlKeyword, t.moduleKeyword], color: 'var(--code-keyword)' },
  { tag: [t.string, t.special(t.string), t.regexp], color: 'var(--code-string)' },
  { tag: [t.number, t.bool, t.null, t.atom], color: 'var(--code-literal)' },
  { tag: [t.propertyName, t.definition(t.propertyName), t.function(t.variableName), t.definition(t.variableName)], color: 'var(--code-name)' },
  { tag: [t.comment, t.meta, t.documentMeta], color: 'var(--sl-color-gray-3)', fontStyle: 'italic' },
  { tag: t.invalid, color: 'var(--code-invalid)' },
]);

/** JavaScript syntax errors from the parse tree, so a typo shows before Run. */
const syntaxErrors = linter((view) => {
  const found: Diagnostic[] = [];
  const tree = ensureSyntaxTree(view.state, view.state.doc.length, 200);
  tree?.iterate({
    enter(node) {
      if (!node.type.isError) return;
      const to = Math.min(view.state.doc.length, Math.max(node.to, node.from + 1));
      found.push({ from: node.from, to, severity: 'error', message: 'Syntax error' });
    },
  });
  return found;
}, { delay: 400 });

/** Each language loads on its own, so a page downloads only the parser its editor needs. */
async function language(name: Language): Promise<Extension> {
  if (name === 'javascript') return [(await import('@codemirror/lang-javascript')).javascript(), syntaxErrors];
  return (await import('@codemirror/lang-yaml')).yaml();
}

/** Turn problems at a line and column into editor positions, clamped to the document. */
export function diagnostics(state: EditorState, problems: Problem[]): Diagnostic[] {
  return problems.map((p) => {
    const line = state.doc.line(Math.min(Math.max(1, p.line), state.doc.lines));
    const from = Math.min(line.to, line.from + Math.max(0, (p.column ?? 1) - 1));
    return { from, to: from === line.to ? from : line.to, severity: p.severity ?? 'error', message: p.message };
  });
}

export async function createEditor(parent: HTMLElement, options: Options) {
  const lang = await language(options.language);
  // tabindex makes the text a Tab stop that axe-core recognizes, so its scroll area counts as reachable.
  const content: Record<string, string> = { spellcheck: 'false', autocapitalize: 'off', autocorrect: 'off', tabindex: '0' };
  if (options.labelledby) content['aria-labelledby'] = options.labelledby;
  else if (options.label) content['aria-label'] = options.label;
  if (options.id) content.id = options.id;
  let silent = false;
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: options.doc,
      extensions: [
        lineNumbers(), highlightActiveLineGutter(), highlightSpecialChars(), history(), drawSelection(),
        indentOnInput(), bracketMatching(), closeBrackets(), highlightActiveLine(), highlightSelectionMatches(),
        lintGutter(), EditorState.tabSize.of(2), syntaxHighlighting(highlight), theme, lang,
        // Tab indents. Escape, then Tab, leaves the editor (CodeMirror's tab focus mode; WCAG 2.1.2).
        keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...lintKeymap, indentWithTab]),
        EditorView.contentAttributes.of(content),
        EditorView.updateListener.of((u) => { if (u.docChanged && !silent) options.onChange(u.state.doc.toString()); }),
      ],
    }),
  });
  return {
    view,
    /** Replace the document when the value changed outside the editor, such as by Reset. */
    set(doc: string) {
      if (doc === view.state.doc.toString()) return;
      silent = true;
      try { view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: doc } }); } finally { silent = false; }
    },
    /** Show problems found outside the editor; an empty list clears them. */
    problems(list: Problem[]) {
      view.dispatch(setDiagnostics(view.state, diagnostics(view.state, list)));
    },
    destroy() { view.destroy(); },
  };
}

export type Editor = Awaited<ReturnType<typeof createEditor>>;
