<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Result } from '../../lib/federation';
import OrgChart from './OrgChart.vue';
import PortalTree from './PortalTree.vue';
import KindAnatomy from './KindAnatomy.vue';
import VocabularyPanel from './VocabularyPanel.vue';
import ScoresPanel from './ScoresPanel.vue';
import '../../styles/federation.css';

/** One scenario's result: organization, kinds, vocabulary, scores and tests, from one view's seat. */
const props = defineProps<{ result: Result; id?: string }>();
const tabs = [
  { key: 'org', label: 'Organization' },
  { key: 'kinds', label: 'Kinds and owners' },
  { key: 'vocabulary', label: 'Vocabulary' },
  { key: 'scores', label: 'Scores' },
  { key: 'tests', label: 'Tests' },
] as const;
const tab = ref<(typeof tabs)[number]['key']>('org');
const views = computed(() => Object.keys(props.result.views ?? {}));
const seat = ref('');
watch(views, (v) => { if (!v.includes(seat.value)) seat.value = v[0] ?? ''; }, { immediate: true });
const view = computed(() => props.result.views?.[seat.value]);
const passed = computed(() => props.result.assertions?.filter((a) => a.passed).length ?? 0);
const errors = computed(() => view.value?.findings.filter((f) => f.severity === 'error').length ?? 0);
const notes = computed(() => props.result.issues?.filter((i) => i.severity === 'warning') ?? []);
const uid = props.id ?? 'fed';
function move(e: KeyboardEvent) {
  const i = tabs.findIndex((t) => t.key === tab.value);
  const next = e.key === 'ArrowRight' ? i + 1 : e.key === 'ArrowLeft' ? i - 1 : -1;
  if (next < 0 && e.key !== 'ArrowLeft') return;
  tab.value = tabs[(next + tabs.length) % tabs.length].key;
  (e.currentTarget as HTMLElement).parentElement?.querySelector<HTMLElement>(`[data-tab='${tab.value}']`)?.focus();
}
</script>

<template>
  <div class="fed not-content">
    <div v-if="result.scenarioErrors?.length" class="fed-banner" data-s="error" role="alert">
      <strong>The scenario doesn't load.</strong>
      <ul><li v-for="(e, i) in result.scenarioErrors" :key="i">{{ e }}</li></ul>
    </div>
    <template v-else>
      <ul v-if="notes.length" class="fed-list" style="margin-bottom: .75rem;" aria-label="Notes about this scenario">
        <li v-for="(n, i) in notes" :key="i">
          <div class="meta"><span class="fed-status" data-s="warning">! note</span><code>{{ n.code }}</code></div>
          <div>{{ n.message }}</div>
        </li>
      </ul>
      <div class="fed-toolbar" style="margin-bottom: .75rem;">
        <span class="fed-status" :data-s="result.ok ? 'pass' : 'fail'">
          {{ result.ok ? '✓' : '✗' }} {{ passed }} of {{ result.assertions.length }} tests pass
        </span>
        <span class="fed-muted">· {{ Object.keys(result.portals).length }} portals · {{ Object.keys(result.packages).length }} packages ·
          {{ result.teamOrder.length }} teams</span>
        <label v-if="views.length > 1" class="fed-muted" style="margin-left: auto;">
          Federated view from
          <select v-model="seat" aria-label="Portal whose federated view to show">
            <option v-for="v in views" :key="v" :value="v">{{ result.portals[v]?.title ?? v }}</option>
          </select>
        </label>
      </div>
      <div class="fed-tabs" role="tablist" aria-label="Scenario views">
        <button v-for="t in tabs" :key="t.key" role="tab" type="button" :data-tab="t.key" :id="`${uid}-tab-${t.key}`"
          :aria-selected="tab === t.key" :aria-controls="`${uid}-panel`" :tabindex="tab === t.key ? 0 : -1"
          @click="tab = t.key" @keydown.left.prevent="move" @keydown.right.prevent="move">
          {{ t.label }}
          <template v-if="t.key === 'vocabulary' && errors"> <span class="fed-status" data-s="error">({{ errors }} ✗)</span></template>
          <template v-if="t.key === 'tests'"> ({{ passed }}/{{ result.assertions.length }})</template>
        </button>
      </div>
      <div :id="`${uid}-panel`" class="fed-panel" role="tabpanel" :aria-labelledby="`${uid}-tab-${tab}`">
        <div v-if="tab === 'org'" class="fed-stack">
          <OrgChart :result="result" />
          <section>
            <h4>Portals and the packages they include</h4>
            <PortalTree :result="result" />
          </section>
        </div>
        <template v-else-if="!view">
          <p class="fed-muted">No portal in this scenario has children, so there is no federated view.</p>
        </template>
        <KindAnatomy v-else-if="tab === 'kinds'" :result="result" :view="view" />
        <VocabularyPanel v-else-if="tab === 'vocabulary'" :result="result" :view="view" />
        <ScoresPanel v-else-if="tab === 'scores'" :result="result" :view="view" />
        <ul v-if="tab === 'tests'" class="fed-list">
          <li v-for="(a, i) in result.assertions" :key="i">
            <div class="meta">
              <span class="fed-status" :data-s="a.passed ? 'pass' : 'fail'">{{ a.passed ? '✓ pass' : '✗ fail' }}</span>
              <span>{{ a.name }}</span>
            </div>
            <pre><code>{{ a.expect }}</code></pre>
            <div v-if="a.error" class="fed-status" data-s="fail">{{ a.error }}</div>
          </li>
        </ul>
      </div>
    </template>
  </div>
</template>
