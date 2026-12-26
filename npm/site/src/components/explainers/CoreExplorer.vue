<script setup lang="ts">
import { computed, ref } from 'vue';
import LayerMap from '@seikika/ui/components/LayerMap.vue';
import type { Layer } from '@seikika/ui/layer-map';
import '@seikika/ui/components.css';
import data from '../../../.generated/architecture.json';

/** What is inside the core and what is built on it. Every number and name is measured from the checkout at build time. */
const picked = ref('panels');
const capability = computed(() => data.capabilities.find(c => c.id === picked.value));
const size = (lines: number) => lines < 950 ? String(lines) : (lines / 1000).toFixed(lines < 9950 ? 1 : 0) + 'k';
const layers: Layer[] = [
  { id: 'programs', label: 'Connectors and surfaces', dense: true,
    detail: 'Programs of their own. Each knows one product. A connector reads it, and a surface answers its API.',
    blocks: data.programs.map(p => ({ id: p.id, label: p.kind === 'surface' ? p.label + ' API' : p.label })) },
  { id: 'core', label: 'Core', detail: 'One program, seikika. Sizes are lines of Rust.',
    blocks: data.parts.map(p => ({ id: 'part:' + p.id, label: p.label, note: size(p.lines) + ' lines' })) },
  { id: 'settings', label: 'Packages', dense: true, detail: 'YAML that a portal includes. It holds kinds, rules, panels and scorecards.',
    blocks: data.packages.map(p => ({ id: 'package:' + p, label: p.replace(/^(tools|portfolio)\//, '') + (p.startsWith('tools/') ? ' panel' : '') })) },
];
const lit = computed(() => capability.value ? [...capability.value.programs, ...capability.value.uses.map(id => 'part:' + id), ...capability.value.packages.map(p => 'package:' + p)] : []);
const usedParts = computed(() => data.parts.filter(p => capability.value?.uses.includes(p.id)));
</script>

<template>
  <section class="explainer not-content" aria-label="Core explorer">
    <fieldset>
      <legend>Show what a capability uses</legend>
      <label><input v-model="picked" type="radio" name="capability" value=""><span>Nothing</span></label>
      <label v-for="c in data.capabilities" :key="c.id"><input v-model="picked" type="radio" name="capability" :value="c.id"><span>{{ c.label }}</span></label>
    </fieldset>
    <p class="says" role="status">{{ capability?.summary ?? 'Pick a capability to see which parts it uses.' }}</p>
    <LayerMap :layers="layers" :lit="lit" label="Programs, core parts and packages">
      <template #after="{ layer }">
        <ul v-if="layer.id === 'core' && usedParts.length" class="does">
          <li v-for="p in usedParts" :key="p.id"><strong>{{ p.label }}</strong> {{ p.does }}</li>
        </ul>
      </template>
    </LayerMap>
  </section>
</template>

<style src="./explainer.css"></style>
<style scoped>
.does { display: grid !important; grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr)) !important; gap: .35rem 1.25rem !important; margin-top: 1rem !important; }
.does li { display: block; min-height: 0; padding: 0; border: 0; background: none; font-size: .9rem; line-height: 1.4; }
</style>
