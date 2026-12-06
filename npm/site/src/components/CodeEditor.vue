<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import type { Editor, Language, Problem } from '../lib/editor';

/** A code editor for the docs sandboxes. The page renders a plain textarea, which works before the
 * island hydrates and without JavaScript; once mounted, CodeMirror replaces it with line numbers,
 * highlighting, bracket matching, search, undo and inline problems. Use it with `v-model`. */
const props = defineProps<{
  modelValue: string;
  language: Language;
  /** The accessible name, or the id of an element that names the editor. */
  label?: string;
  labelledby?: string;
  /** The id of the editable element, for tests and links. */
  id?: string;
  /** Problems to mark in the text, such as an engine's parse errors. */
  problems?: Problem[];
  /** CSS height of the editor, such as `26rem`. */
  height?: string;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: string] }>();

const host = ref<HTMLElement>();
const plain = ref<HTMLTextAreaElement>();
const editor = shallowRef<Editor | null>(null);
let gone = false;

onMounted(async () => {
  let created: Editor;
  try {
    const { createEditor } = await import('../lib/editor');
    if (gone || !host.value) return;
    created = await createEditor(host.value, {
      doc: props.modelValue, language: props.language, label: props.label, labelledby: props.labelledby, id: props.id,
      onChange: (doc) => emit('update:modelValue', doc),
    });
  } catch (e) {
    // The plain textarea stays and still edits; say why the editor did not load.
    console.warn('The code editor did not load; editing in plain text.', e);
    return;
  }
  if (gone) { created.destroy(); return; }
  // The reader may have typed in the textarea while the editor loaded.
  created.set(props.modelValue);
  const typing = plain.value && document.activeElement === plain.value ? plain.value.selectionStart : null;
  editor.value = created;
  if (typing !== null) { created.view.focus(); created.view.dispatch({ selection: { anchor: Math.min(typing, created.view.state.doc.length) } }); }
  if (props.problems?.length) created.problems(props.problems);
});
watch(() => props.modelValue, (doc) => editor.value?.set(doc));
watch(() => props.problems, (list) => editor.value?.problems(list ?? []));
onBeforeUnmount(() => { gone = true; editor.value?.destroy(); });
</script>

<template>
  <div class="code-editor" :style="height ? { '--editor-height': height } : undefined">
    <textarea
      v-if="!editor" ref="plain" :id="id" :value="modelValue" :aria-label="labelledby ? undefined : label" :aria-labelledby="labelledby"
      wrap="off" spellcheck="false" autocapitalize="off" autocomplete="off"
      @input="emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)" />
    <div ref="host" />
  </div>
</template>

<style>
/* Syntax colors: the brand's 300 shades on the dark theme's ink and its 600 shades on the light theme's
   paper, which is what each theme's plain `--sl-color-<hue>` holds. All clear 4.5:1 on that background. */
.code-editor {
  --code-keyword: var(--sl-color-purple); --code-string: var(--sl-color-green); --code-literal: var(--sl-color-orange);
  --code-name: var(--sl-color-blue); --code-invalid: var(--sl-color-red);
}
.code-editor textarea {
  display: block; inline-size: 100%; block-size: var(--editor-height, 26rem); box-sizing: border-box; resize: vertical;
  tab-size: 2; white-space: pre; overflow: auto; padding: .5rem .75rem;
  font-family: var(--__sl-font-mono, var(--sl-font-system-mono, ui-monospace, monospace)); font-size: .8rem; line-height: 1.5;
  color: var(--sl-color-white); background: var(--sl-color-black); border: 1px solid var(--sl-color-gray-5); border-radius: 8px;
}
.code-editor textarea:focus-visible { outline: 2px solid var(--sl-color-accent); outline-offset: 2px; }
</style>
