<script setup lang="ts">
import { computed } from 'vue';
import OrgGraph from './OrgGraph.vue';

/** One way of making a change, at one step: the organization as it stands, which invariants
 * hold, what the step added, and, for a planned change that stopped, what stopped it. */
const props = defineProps<{ run: any; index: number; title: string; summary: string; focus?: string }>();

const states = computed(() => props.run.trace.states as any[]);
const at = computed(() => Math.min(props.index, states.value.length - 1));
const state = computed(() => states.value[at.value]);
const finished = computed(() => props.index >= states.value.length - 1);
const blocked = computed(() => props.run.plan.blocked);
const rooted = computed(() => (states.value[0].portals as any[]).filter((p) => p.parent).map((p) => p.portal));
const invariants = computed(() => Object.entries(props.run.trace.invariants as Record<string, { held: boolean; means: string }>)
  .map(([name, v]) => ({ name, means: v.means, now: state.value.invariants[name] as boolean })));
const verdict = computed(() => {
  const broke = invariants.value.filter((i) => !props.run.trace.invariants[i.name].held).map((i) => i.name);
  if (broke.length) return { s: 'error', text: `breaks ${broke.join(', ')}` };
  if (blocked.value) return { s: 'warning', text: 'stops before an invalid state' };
  return { s: 'ok', text: 'every state holds' };
});
const phase = computed(() => state.value.step?.phase ?? 'start');
</script>

<template>
  <section class="evo-run" :aria-label="title">
    <header>
      <h4>{{ title }}</h4>
      <span class="fed-status" :data-s="verdict.s">{{ verdict.text }}</span>
    </header>
    <p class="fed-muted evo-sum">{{ summary }}</p>
    <p class="evo-step"><span class="evo-phase" :data-p="phase">{{ phase }}</span>
      {{ state.step?.label ?? 'The organization before the change' }}
      <span class="fed-muted"> · state {{ at }} of {{ states.length - 1 }}</span></p>
    <OrgGraph :portals="state.portals" :rooted="rooted" :focus="focus" />
    <ul class="evo-inv" aria-label="Invariants in this state">
      <li v-for="i in invariants" :key="i.name" :data-ok="i.now" :title="i.means">{{ i.now ? '✓' : '✗' }} {{ i.name }}</li>
    </ul>
    <div v-if="finished && blocked" class="evo-blocked" role="status">
      <strong>Stopped before “{{ blocked.before }}”.</strong> That step would have added:
      <ul><li v-for="(e, n) in blocked.errors" :key="n"><code>{{ e.code }}</code> at {{ e.at }}: {{ e.message }}</li></ul>
      Someone has to decide this; nothing that is live broke.
    </div>
    <ul v-if="state.errors.length" class="fed-list evo-errors" aria-label="Errors this state added">
      <li v-for="(e, n) in state.errors" :key="n"><span class="fed-status" data-s="error">error</span> <code>{{ e.code }}</code> at {{ e.at }}: {{ e.message }}</li>
    </ul>
    <ul v-if="state.regressions.length" class="fed-list evo-errors" aria-label="Levels that fell in this state">
      <li v-for="(r, n) in state.regressions.slice(0, 6)" :key="n">
        <span class="fed-status" :data-s="state.invariants.accepted ? 'warning' : 'error'">{{ state.invariants.accepted ? 'accepted' : 'unaccepted' }}</span>
        {{ r.entity }} on {{ r.scorecard }} in {{ r.portal }}: {{ r.from }} → {{ r.to }}
      </li>
      <li v-if="state.regressions.length > 6" class="fed-muted">and {{ state.regressions.length - 6 }} more</li>
    </ul>
  </section>
</template>

<style>
.evo-run { border: 1px solid var(--sl-color-hairline); border-radius: var(--fed-radius); padding: .8rem 1rem; min-width: 0; display: grid; gap: .5rem; align-content: start; }
.evo-run header { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: .5rem; }
.evo-run h4 { margin: 0; font-size: 1rem; color: var(--sl-color-white); }
.evo-sum, .evo-step { margin: 0; }
.evo-phase { font-size: .75rem; font-weight: 650; text-transform: uppercase; letter-spacing: .04em; padding: .05rem .45rem; border-radius: 99px; border: 1px solid var(--sl-color-gray-4); color: var(--sl-color-gray-2); }
.evo-phase[data-p='joint'] { border-color: var(--fed-warn); color: var(--fed-warn); }
.evo-phase[data-p='commit'], .evo-phase[data-p='adopt'], .evo-phase[data-p='retire'] { border-color: var(--fed-ok); color: var(--fed-ok); }
.evo-phase[data-p='drop'], .evo-phase[data-p='in-place'] { border-color: var(--fed-error); color: var(--fed-error); }
.evo-inv { display: flex; flex-wrap: wrap; gap: .3rem; list-style: none; padding: 0; margin: 0; }
.evo-inv li { font-size: .8rem; padding: .1rem .5rem; border-radius: 99px; border: 1px solid var(--fed-ok); color: var(--fed-ok); cursor: help; }
.evo-inv li[data-ok='false'] { border-color: var(--fed-error); color: var(--fed-error); font-weight: 650; }
.evo-blocked { border-left: 3px solid var(--fed-warn); padding: .4rem .7rem; background: color-mix(in srgb, var(--fed-warn) 8%, transparent); }
.evo-blocked ul { margin: .3rem 0; }
.evo-errors { margin: 0; }
</style>
