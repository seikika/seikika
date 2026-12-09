<script setup lang="ts">
import { computed, onMounted, reactive, ref, shallowRef } from 'vue';
import generated from '../../.generated/standards.json';
import { fetchEngine } from '../lib/wasm.mjs';

const { wasm } = defineProps<{ wasm: string }>();
const { source, record, initial } = generated;
const files = {
  manifest: 'seikika.yaml',
  guide: 'README.md',
  recipe: 'recipe.json',
} as const;
const audiences = {
  human: 'Human docs',
  skill: 'Agent skill',
  reviewRule: 'Review rules',
} as const;

type SourceFile = keyof typeof files;
type Audience = keyof typeof audiences;
type Output = Omit<typeof initial, 'score' | 'rubric' | 'card'> & {
  score: { level: string; rules?: Record<string, string> } | null;
  rubric: typeof initial.rubric | null;
  card: Omit<typeof initial.card, 'rules'> & {
    rules: (Omit<typeof initial.card.rules[number], 'title'> & { title: string | null })[];
  };
};

const draft = reactive({ ...source });
const compiled = shallowRef(source);
const result = shallowRef<Output>(initial);
const file = ref<SourceFile>('manifest');
const audience = ref<Audience>('human');
const ready = ref(false);
const busy = ref(false);
const error = ref('');
const message = ref('');
let engine: Awaited<ReturnType<typeof fetchEngine>> | undefined;

const dirty = computed(() => Object.keys(files).some((key) => {
  const name = key as SourceFile;
  return compiled.value[name] !== draft[name];
}));
const status = computed(() => {
  if (busy.value) return 'Compiling…';
  if (error.value) return 'The edit failed to compile. The output shows the last successful build.';
  if (dirty.value) return 'Source changed. Compile to update the outputs.';
  return message.value;
});
const path = computed(() => audience.value === 'skill'
  ? `.agents/skills/${result.value.name}/SKILL.md`
  : `.opencodereview/rules/${result.value.name}.md`);
const artifact = computed(() => audience.value === 'human' ? '' : result.value[audience.value]);

onMounted(() => { ready.value = true; });

async function compile() {
  const snapshot = { ...draft };
  busy.value = true;
  error.value = '';
  message.value = '';
  try {
    engine ??= await fetchEngine(wasm);
    result.value = engine.call('compile', { ...snapshot, record });
    compiled.value = snapshot;
    message.value = 'All three outputs updated.';
  } catch (failure) {
    error.value = (failure instanceof Error ? failure.message : String(failure))
      .replace(/^engine compile: /, '');
  } finally {
    busy.value = false;
  }
}

function reset() {
  Object.assign(draft, source);
  compiled.value = source;
  result.value = initial;
  error.value = '';
  message.value = 'Example restored.';
}

function download() {
  const url = URL.createObjectURL(new Blob([artifact.value], { type: 'text/markdown;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = path.value.split('/').at(-1) ?? '';
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 0);
}
</script>

<template>
  <div class="workbench">
    <section class="pane" aria-labelledby="standard-source">
      <h2 id="standard-source">Standard source</h2>
      <fieldset :disabled="!ready">
        <legend class="sr-only">Source file</legend>
        <label v-for="(name, key) in files" :key="key">
          <input v-model="file" class="sr-only" type="radio" name="standards-file" :value="key" />
          <span>{{ name }}</span>
        </label>
      </fieldset>
      <textarea
        v-model="draft[file]"
        :aria-label="files[file]"
        :readonly="!ready"
        spellcheck="false"
        autocapitalize="off"
        autocomplete="off"
        wrap="off"
        @input="error = ''"
      />
      <div class="actions">
        <button type="button" class="primary" :disabled="!ready || busy" @click="compile">Compile outputs</button>
        <button type="button" :disabled="!ready || busy" @click="reset">Reset example</button>
      </div>
      <p role="status" class="status">{{ status }}</p>
      <pre v-if="error" class="error" role="alert">{{ error }}</pre>
    </section>

    <section class="pane" aria-labelledby="published-output">
      <h2 id="published-output">Published output</h2>
      <fieldset :disabled="!ready">
        <legend class="sr-only">Audience output</legend>
        <label v-for="(name, key) in audiences" :key="key">
          <input v-model="audience" class="sr-only" type="radio" name="standards-audience" :value="key" />
          <span>{{ name }}</span>
        </label>
      </fieldset>

      <div v-if="audience === 'human'" class="human">
        <h3>{{ result.card.title || result.card.name }}</h3>
        <p v-if="result.card.description">{{ result.card.description }}</p>
        <dl class="metadata">
          <div><dt>Owner</dt><dd><code>{{ result.card.owner }}</code></dd></div>
          <div v-if="result.card.track"><dt>Track</dt><dd>{{ result.card.track }}</dd></div>
        </dl>

        <h4>Automated checks</h4>
        <p class="context">The fixture <code>{{ record.external_id }}</code> has {{ record.data.lines }} lines.</p>
        <ul class="checks">
          <li v-for="rule in result.card.rules" :key="rule.name">
            <div class="rule-heading">
              <strong>{{ rule.title || rule.name }}</strong>
              <span class="verdict" :data-verdict="result.score?.rules?.[rule.name]">
                {{ result.score?.rules?.[rule.name] ?? (result.score?.level === 'skipped' ? 'skipped' : 'no result') }}
              </span>
            </div>
            <p>Passes when <code>{{ rule.check }}</code></p>
            <p v-if="rule.rationale">{{ rule.rationale }}</p>
            <p v-if="rule.fix">{{ rule.fix }}</p>
          </li>
        </ul>

        <template v-if="result.rubric">
          <h4>Review criteria</h4>
          <ul class="criteria">
            <li v-for="criterion in result.rubric.criteria" :key="criterion.name">{{ criterion.question }}</li>
          </ul>
        </template>
        <details>
          <summary>Selected author guidance</summary>
          <pre class="guide" tabindex="0" aria-label="Selected guide excerpt">{{ result.guideSections.trim() }}</pre>
        </details>
      </div>

      <div v-else class="artifact">
        <p v-if="audience === 'skill'" class="context">An editing agent reads the local check command, scope, rule and supporting guide.</p>
        <p v-else class="context">Open Code Review can load this checklist through <code>rule.json</code>. The rubric directs the reviewer toward behavior that needs judgment.</p>
        <div class="file-heading">
          <code>{{ path }}</code>
          <button :disabled="!ready" type="button" @click="download">Download file</button>
        </div>
        <pre tabindex="0" :aria-label="audiences[audience]"><code>{{ artifact }}</code></pre>
      </div>
    </section>
  </div>
  <noscript><p>The initial human preview is available above. Enable JavaScript to edit and compile the example in your browser.</p></noscript>
</template>

<style scoped>
.workbench {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 1rem;
  margin-block: 1.5rem;
}
.pane {
  min-width: 0;
  padding: clamp(.75rem, 2vw, 1.25rem);
  border: 1px solid var(--sl-color-gray-5);
  border-radius: .75rem;
  background: var(--sl-color-bg-sidebar);
}
.pane h2 { margin: 0 0 .75rem; font-size: var(--sl-text-xl); }
.pane h3 { margin: 0; font-size: var(--sl-text-xl); }
.pane h4 { margin: 1rem 0 .3rem; font-size: var(--sl-text-base); }
.pane p { margin: .45rem 0; }
.pane code { overflow-wrap: anywhere; }
.pane fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: .35rem;
  padding: 0;
  border: 0;
  margin: 0 0 .75rem;
  min-width: 0;
}
.pane label { position: relative; display: inline-flex; margin: 0; cursor: pointer; }
.pane label span, .pane button {
  padding: .35rem .65rem;
  min-height: 2.25rem;
  border: 1px solid var(--sl-color-gray-5);
  border-radius: .35rem;
  background: var(--sl-color-bg);
  color: var(--sl-color-white);
  font: inherit;
  font-size: var(--sl-text-sm);
}
.pane label span { display: inline-grid; place-items: center; }
.pane label :checked + span {
  border-color: var(--sl-color-text-accent);
  color: var(--sl-color-text-accent);
  font-weight: 650;
}
.pane :focus-visible, .pane input:focus-visible + span {
  outline: 2px solid var(--sl-color-text-accent);
  outline-offset: 2px;
}
.pane button { cursor: pointer; }
.pane button:disabled { opacity: .65; cursor: default; }
.pane button.primary {
  background: var(--sl-color-text-accent);
  border-color: var(--sl-color-text-accent);
  color: var(--sl-color-bg);
  font-weight: 650;
}
.pane textarea, .pane pre {
  display: block;
  width: 100%;
  padding: .7rem .8rem;
  border: 1px solid var(--sl-color-gray-5);
  border-radius: .5rem;
  margin: 0;
  background: var(--sl-color-bg);
  color: var(--sl-color-white);
  font: var(--sl-text-sm)/1.6 var(--sl-font-system-mono);
  overflow: auto;
}
.pane textarea { min-height: 15rem; height: 26rem; resize: vertical; tab-size: 2; }
.pane pre { max-height: 29rem; }
.pane pre code { padding: 0; background: transparent; font: inherit; }
.pane .actions, .file-heading { display: flex; margin-top: .75rem; gap: .45rem; flex-wrap: wrap; align-items: center; }
.pane .status, .context { color: var(--sl-color-gray-2); font-size: var(--sl-text-sm); }
.pane .error { color: var(--sl-color-red); white-space: pre-wrap; overflow-wrap: anywhere; }
.file-heading { justify-content: space-between; margin-bottom: .5rem; }
.human { padding: .8rem; border: 1px solid var(--sl-color-gray-5); border-radius: .5rem; background: var(--sl-color-bg); }
.metadata { display: flex; flex-wrap: wrap; gap: .35rem 1rem; margin: .6rem 0; }
.metadata div { margin: 0; }
.metadata dt { color: var(--sl-color-gray-2); font-size: var(--sl-text-xs); }
.metadata dd { margin: 0; }
.checks { margin: .5rem 0 0; padding: 0; list-style: none; }
.checks li { border-inline-start: .2rem solid var(--sl-color-gray-5); padding: .3rem .7rem; overflow-wrap: anywhere; }
.checks p { font-size: var(--sl-text-sm); }
.rule-heading { display: flex; flex-wrap: wrap; justify-content: space-between; gap: .3rem; }
.verdict { align-self: start; padding: 0 .45rem; border: 1px solid currentcolor; border-radius: .3rem; font-size: var(--sl-text-sm); }
.verdict[data-verdict="fail"] { color: var(--sl-color-red); }
.verdict[data-verdict="pass"] { color: var(--sl-color-green); }
.criteria { margin: .35rem 0 0; }
.human details { margin: .75rem 0 0; }
.human .guide { white-space: pre-wrap; overflow-wrap: anywhere; }
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
@media (max-width: 52rem) {
  .workbench { grid-template-columns: minmax(0, 1fr); }
  .pane textarea { height: 20rem; }
}
</style>
