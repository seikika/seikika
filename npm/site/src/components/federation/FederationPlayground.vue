<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { engine, pack, squadCount, unpack, withSquads, type Result } from '../../lib/federation';
import ScenarioView from './ScenarioView.vue';
import CodeEditor from '../CodeEditor.vue';
import type { Problem } from '../../lib/editor';
import '../../styles/federation.css';

/** Edit an organization scenario and watch Seikika validate, compose and test it in the browser. */
const props = defineProps<{ scenarios: { name: string; title: string; pattern: string; yaml: string }[]; wasm: string; initial: Result }>();
const evaluate = engine(props.wasm);
const name = ref(props.scenarios[0]?.name ?? '');
const yaml = ref(props.scenarios[0]?.yaml ?? '');
const result = ref<Result>(props.initial);
// The YAML the shown result was evaluated from, so its problems are marked only on that text.
const evaluated = ref(yaml.value);
const status = ref<'loading' | 'ready' | 'running' | 'error'>('loading');
const message = ref('Loading the engine…');
const ms = ref(0);
const shared = ref('');
let timer: ReturnType<typeof setTimeout> | undefined;
let run = 0;

const edited = computed(() => yaml.value !== props.scenarios.find((s) => s.name === name.value)?.yaml);

async function go() {
  const mine = ++run;
  status.value = 'running';
  const t = performance.now();
  try {
    const text = yaml.value;
    const r = await evaluate(text);
    if (mine !== run) return;
    result.value = r;
    evaluated.value = text;
    ms.value = Math.round(performance.now() - t);
    status.value = 'ready';
    message.value = '';
  } catch (e) {
    if (mine !== run) return;
    status.value = 'error';
    message.value = `The engine stopped: ${(e as Error).message}. Undo the last edit, or reload the scenario.`;
  }
}

// The squad count lives in the YAML (`squads.count`); the control reads and rewrites it.
const squads = computed(() => squadCount(yaml.value));
function setSquads(e: Event) {
  const n = Math.min(500, Math.max(1, Math.round(Number((e.target as HTMLInputElement).value) || 1)));
  yaml.value = withSquads(yaml.value, n);
}

watch(yaml, () => {
  shared.value = '';
  clearTimeout(timer);
  timer = setTimeout(go, 250);
});

function load(n: string) {
  const s = props.scenarios.find((x) => x.name === n);
  if (!s) return;
  name.value = n;
  yaml.value = s.yaml;
  history.replaceState(null, '', `#${n}`);
}

async function share() {
  const url = `${location.origin}${location.pathname}#yaml=${await pack(yaml.value)}`;
  history.replaceState(null, '', url);
  try { await navigator.clipboard.writeText(url); shared.value = 'Link copied'; } catch { shared.value = 'Link in the address bar'; }
}

// The engine reports scenario problems "at line L column C"; mark them where they are.
const problems = computed<Problem[]>(() => evaluated.value !== yaml.value ? [] : (result.value.issues ?? []).flatMap((i) => {
  const at = i.message.match(/ at line (\d+) column (\d+)$/);
  return at ? [{ line: Number(at[1]), column: Number(at[2]), message: i.message, severity: i.severity }] : [];
}));

onMounted(async () => {
  const hash = decodeURIComponent(location.hash.slice(1));
  if (hash.startsWith('yaml=')) {
    try { yaml.value = await unpack(hash.slice(5)); name.value = ''; } catch { message.value = 'That share link is damaged.'; }
  } else if (props.scenarios.some((s) => s.name === hash)) {
    load(hash);
  }
  const asked = Number(new URLSearchParams(location.search).get('squads'));
  if (asked > 1) yaml.value = withSquads(yaml.value, Math.min(500, Math.round(asked)));
  await go();
});
</script>

<template>
  <div class="fed fed-play not-content">
    <div class="fed-editor">
      <div class="fed-toolbar">
        <label>
          <span class="fed-muted">Scenario</span>
          <select :value="name" aria-label="Load a scenario" @change="load(($event.target as HTMLSelectElement).value)">
            <option v-if="!name" value="">Shared scenario</option>
            <option v-for="s in scenarios" :key="s.name" :value="s.name">{{ s.pattern }}: {{ s.title }}</option>
          </select>
        </label>
        <button type="button" :disabled="!edited" @click="load(name)">Reset</button>
        <button type="button" @click="share">Share</button>
        <label v-if="squads !== null" title="Copies of the scenario's full-stack squad. Above one, the tests become invariants that must hold for any number.">
          <span class="fed-muted">Full-stack squads</span>
          <input type="number" min="1" max="500" :value="squads" aria-label="Number of full-stack squads" @change="setSquads" />
        </label>
        <span v-if="shared" class="fed-muted" role="status">{{ shared }}</span>
      </div>
      <p id="fed-yaml-label" class="fed-muted">
        Scenario YAML: teams, packages, portals, records and assertions. Edits re-run as you type.
      </p>
      <CodeEditor id="fed-yaml" v-model="yaml" language="yaml" labelledby="fed-yaml-label" :problems="problems"
        height="min(72vh, 52rem)" />
      <div class="fed-banner" :data-scenario="status === 'ready' && evaluated === yaml ? result.name : undefined"
        :data-s="status === 'error' ? 'error' : ''" role="status" aria-live="polite">
        <template v-if="status === 'loading'">{{ message }}</template>
        <template v-else-if="status === 'error'">{{ message }}</template>
        <template v-else>
          Evaluated in {{ ms }} ms by Seikika compiled to WebAssembly: real validation, derivation and composition.
          Press Tab to indent; Escape, then Tab, to leave the editor.
        </template>
      </div>
    </div>
    <ScenarioView :result="result" id="play" />
  </div>
</template>
