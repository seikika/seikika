<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { simulator } from '../../lib/federation';
import { rove } from '../../lib/rove';
import ChangeStepper from './ChangeStepper.vue';
import PeerNetwork from './PeerNetwork.vue';
import '../../styles/federation.css';

/** The evolution simulator: a change to an organization made the naive way and as a protocol,
 * side by side, one state at a time; and portals federating without a root, one gossip round at
 * a time. Every state was evaluated by Seikika compiled to WebAssembly. */
interface Scenario { name: string; title: string; yaml: string; portals: { key: string; parent: string | null }[] }
const props = defineProps<{ evolution: any; scenarios: Scenario[]; wasm: string }>();
const simulate = simulator(props.wasm);

type Tab = 'reorg' | 'evolve' | 'peers';
const tab = ref<Tab>('reorg');
const tabs: { id: Tab; label: string }[] = [
  { id: 'reorg', label: 'Reorganize' },
  { id: 'evolve', label: 'Change a standard' },
  { id: 'peers', label: 'Peers without a root' },
];
const custom = ref<any>();
const presets = computed(() => tab.value === 'peers' ? props.evolution.peers
  : [...props.evolution.changes.filter((c: any) => c.change.kind === tab.value), ...(tab.value === 'reorg' && custom.value ? [custom.value] : [])]);
const pick = ref<Record<Tab, string>>({
  reorg: props.evolution.changes.find((c: any) => c.change.kind === 'reorg')?.name,
  evolve: props.evolution.changes.find((c: any) => c.change.kind === 'evolve')?.name,
  peers: props.evolution.peers[0]?.name,
});
const preset = computed(() => presets.value.find((p: any) => p.name === pick.value[tab.value]) ?? presets.value[0]);
function tabKey(e: KeyboardEvent) {
  const k = rove(e, tabs.map((t) => t.id), tab.value);
  if (k) tab.value = k;
}
function presetKey(e: KeyboardEvent) {
  const k = rove(e, presets.value.map((p: any) => p.name as string), preset.value?.name);
  if (k) pick.value[tab.value] = k;
}

// One clock for both runs (or the gossip rounds): step, play, scrub.
const index = ref(0);
const selected = ref('');
const length = computed(() => {
  if (!preset.value) return 1;
  if (tab.value === 'peers') return preset.value.trace.rounds.length;
  return Math.max(preset.value.naive.trace.states.length, preset.value.planned.trace.states.length + (preset.value.planned.plan.blocked ? 1 : 0));
});
const first = computed(() => (tab.value === 'peers' ? 1 : 0));
const lastIndex = computed(() => (tab.value === 'peers' ? length.value : length.value - 1));
const playing = ref(false);
let timer: ReturnType<typeof setInterval> | undefined;
function stop() { playing.value = false; clearInterval(timer); }
function play() {
  if (index.value >= lastIndex.value) index.value = first.value;
  playing.value = true;
  timer = setInterval(() => { if (index.value >= lastIndex.value) stop(); else index.value++; }, tab.value === 'peers' ? 900 : 1600);
}
watch([tab, preset], () => {
  stop();
  index.value = first.value;
  selected.value = tab.value === 'peers' ? Object.keys(preset.value?.trace.rounds[0].nodes ?? {})[0] ?? '' : '';
}, { immediate: true });
onBeforeUnmount(stop);
const focus = computed(() => preset.value?.change?.portal);

// Try another move, computed in the browser.
const sName = ref(props.scenarios.find((s) => s.name === 'deep-hierarchy')?.name ?? props.scenarios[0]?.name);
const scenario = computed(() => props.scenarios.find((s) => s.name === sName.value));
const movable = computed(() => scenario.value?.portals.filter((p) => p.parent) ?? []);
const mPortal = ref('');
const mTo = ref('');
const below = (a: string, b: string) => {
  const parents = new Map(scenario.value?.portals.map((p) => [p.key, p.parent]));
  for (let at: string | null | undefined = b; at; at = parents.get(at)) if (at === a) return true;
  return false;
};
const targetsOf = (portal: string) => scenario.value?.portals.filter((p) => p.key !== portal
  && scenario.value!.portals.find((x) => x.key === portal)?.parent !== p.key && !below(portal, p.key)) ?? [];
const targets = computed(() => targetsOf(mPortal.value));
// Start from a portal that has somewhere to go (a division's only child may have nowhere).
// Another organization's portals may share a key, so pick the target again whenever either changes.
watch(sName, () => { mPortal.value = movable.value.find((p) => targetsOf(p.key).length)?.key ?? ''; }, { immediate: true });
watch([sName, mPortal], () => { mTo.value = targets.value[0]?.key ?? ''; }, { immediate: true });
const running = ref(false);
const failure = ref('');
async function tryMove() {
  if (!scenario.value || !mPortal.value || !mTo.value) return;
  running.value = true;
  failure.value = '';
  try {
    const change = { kind: 'reorg', portal: mPortal.value, to: mTo.value };
    const req = (planned: boolean) => ({ kind: 'change', scenario: scenario.value!.yaml, change, planned });
    const [naive, planned] = [await simulate(req(false)), await simulate(req(true))];
    custom.value = {
      name: 'custom', title: `Your move: ${mPortal.value} under ${mTo.value}`, scenario: sName.value, change, naive, planned,
      story: `Computed in your browser just now: ${scenario.value.title}, moving ${mPortal.value} under ${mTo.value}.`,
    };
    pick.value.reorg = 'custom';
  } catch (e) {
    failure.value = `The engine stopped: ${(e as Error).message}`;
  } finally {
    running.value = false;
  }
}
</script>

<template>
  <div class="fed not-content evo">
    <div class="fed-tabs" role="tablist" aria-label="What to simulate">
      <button v-for="t in tabs" :key="t.id" type="button" role="tab" :aria-selected="tab === t.id" :tabindex="tab === t.id ? 0 : -1"
        @click="tab = t.id" @keydown="tabKey">{{ t.label }}</button>
    </div>
    <div class="evo-presets" role="radiogroup" aria-label="Example">
      <button v-for="p in presets" :key="p.name" type="button" role="radio" :aria-checked="preset?.name === p.name"
        :tabindex="preset?.name === p.name ? 0 : -1" @click="pick[tab] = p.name" @keydown="presetKey">{{ p.title }}</button>
    </div>
    <p v-if="preset" class="evo-story"><strong>{{ preset.scenario }}.</strong> {{ preset.story }}</p>

    <div class="evo-controls" role="group" aria-label="Step through">
      <button @click="index = first; stop()" aria-label="First">⏮</button>
      <button @click="index = Math.max(first, index - 1); stop()" aria-label="Back">◀</button>
      <button v-if="!playing" @click="play" aria-label="Play">▶ Play</button>
      <button v-else @click="stop" aria-label="Pause">⏸ Pause</button>
      <button @click="index = Math.min(lastIndex, index + 1); stop()" aria-label="Forward">▶|</button>
      <button @click="index = lastIndex; stop()" aria-label="Last">⏭</button>
      <input type="range" :min="first" :max="lastIndex" v-model.number="index" :aria-label="tab === 'peers' ? 'Round' : 'Step'" @input="stop" />
      <span class="fed-muted">{{ tab === 'peers' ? `round ${index} of ${lastIndex}` : `step ${index} of ${lastIndex}` }}</span>
    </div>

    <div v-if="preset && tab !== 'peers'" class="evo-runs">
      <ChangeStepper :run="preset.naive" :index="index" :focus="focus" title="Naive"
        :summary="tab === 'reorg' ? 'Two owners act on their own: the old parent stops reading the portal, then the new one starts.' : 'The shared package is edited in place: every portal that includes it changes at once.'" />
      <ChangeStepper :run="preset.planned" :index="index" :focus="focus" title="As a protocol"
        :summary="tab === 'reorg' ? 'Joint, then commit: the new parent reads the portal beside the old one, then one step lets go and rewrites every path to it. Checked before each step.' : 'Expand, migrate, contract: the new version is published beside the old, each portal adopts it and accepts what it costs, and the old version is retired. Checked before each step.'" />
    </div>
    <PeerNetwork v-else-if="preset" :trace="preset.trace" :round="index" :selected="selected" @select="selected = $event" />

    <form v-if="tab === 'reorg'" class="evo-try" @submit.prevent="tryMove">
      <strong>Try your own move</strong>
      <label>Organization <select v-model="sName"><option v-for="s in scenarios" :key="s.name" :value="s.name">{{ s.title }}</option></select></label>
      <label>Move <select v-model="mPortal"><option v-for="p in movable" :key="p.key" :value="p.key">{{ p.key }}</option></select></label>
      <label>under <select v-model="mTo"><option v-for="p in targets" :key="p.key" :value="p.key">{{ p.key }}</option></select></label>
      <button type="submit" :disabled="running || !mTo">{{ running ? 'Running…' : 'Simulate' }}</button>
      <span v-if="failure" class="fed-status" data-s="error">{{ failure }}</span>
    </form>
  </div>
</template>

<style>
.evo-presets { display: flex; flex-wrap: wrap; gap: .4rem; margin-bottom: .6rem; }
.evo-presets button, .evo-controls button, .evo-try button {
  font: inherit; font-size: .85rem; padding: .3rem .7rem; border-radius: 99px; cursor: pointer;
  background: var(--sl-color-black); color: var(--sl-color-gray-2); border: 1px solid var(--sl-color-gray-4);
}
.evo-presets button[aria-checked='true'] { border-color: var(--sl-color-accent); color: var(--sl-color-white); font-weight: 650; }
.evo-presets button:focus-visible, .evo-controls button:focus-visible, .evo-try button:focus-visible { outline: 2px solid var(--sl-color-accent); outline-offset: 2px; }
.evo-story { max-width: 70ch; }
.evo-controls { display: flex; flex-wrap: wrap; align-items: center; gap: .4rem; margin: .6rem 0 1rem; }
.evo-controls input[type='range'] { flex: 1 1 10rem; min-width: 8rem; }
.evo-runs { display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(min(100%, 26rem), 1fr)); }
.evo-try { display: flex; flex-wrap: wrap; align-items: center; gap: .5rem 1rem; margin-top: 1.2rem; padding-top: .8rem; border-top: 1px solid var(--sl-color-hairline); }
.evo-try select { font: inherit; font-size: .85rem; max-width: 14rem; }
.evo-try button:disabled { opacity: .6; cursor: progress; }
</style>
