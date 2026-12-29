<script setup lang="ts">
/** Follow a request from the moment it is sent, on the page that sent it, until its result is checked. */
import { computed, onMounted, onUnmounted, ref } from "vue";
import type { ActionRequest } from "./action-request";
import RunOutputs from "./RunOutputs.vue";
import { activeStates, externalLinks, progressHeading, progressSteps, type FollowedRun, type StepState } from "./lib/run-progress";

const props = defineProps<{ request: ActionRequest; initial: FollowedRun; runHref: string; people: (ids: string[]) => string }>();
defineEmits<{ again: [] }>();
const run = ref<FollowedRun>(props.initial);
const heading = ref<HTMLElement>();
const stale = ref(false);
const asking = ref(false);
const active = computed(() => activeStates.has(run.value.state));
const steps = computed(() => progressSteps(run.value, props.people));
const links = computed(() => externalLinks(run.value));
const SAID: Record<StepState, string> = { done: "Done", current: "Now", todo: "Not yet", stopped: "Stopped here" };

// An approval can take days, so the page asks often at first and then less, and starts over after a change.
const FIRST = 2_000;
const LONGEST = 30_000;
let wait = FIRST;
let timer: ReturnType<typeof setTimeout> | undefined;
let gone = false;
function schedule() {
  clearTimeout(timer);
  if (!gone && active.value) timer = setTimeout(() => { if (document.hidden) schedule(); else void check(); }, wait);
}
async function check() {
  if (asking.value) return;
  asking.value = true;
  try {
    const { status, body } = await props.request("/v1/runs/" + encodeURIComponent(run.value.id), { method: "GET" });
    const next = body as FollowedRun | null;
    if (status !== 200 || !next?.state) throw new Error("status " + status);
    wait = next.state === run.value.state ? Math.min(wait * 1.5, LONGEST) : FIRST;
    run.value = { ...next, id: run.value.id };
    stale.value = false;
  } catch {
    stale.value = true;
    wait = Math.min(wait * 2, LONGEST);
  } finally {
    asking.value = false;
    schedule();
  }
}
/** Somebody who comes back to the page wants to know now. */
function returned() {
  if (document.hidden || !active.value) return;
  wait = FIRST;
  clearTimeout(timer);
  void check();
}
onMounted(() => {
  document.addEventListener("visibilitychange", returned);
  heading.value?.focus();
  void check();
});
onUnmounted(() => { gone = true; clearTimeout(timer); document.removeEventListener("visibilitychange", returned); });
</script>

<template>
  <div class="run-progress" :data-state="run.state">
    <h4 ref="heading" tabindex="-1" role="status">{{ progressHeading(run.state) }}</h4>
    <ol>
      <li v-for="step in steps" :key="step.id" :data-step="step.state" :aria-current="step.state === 'current' ? 'step' : undefined">
        <strong>{{ step.label }}</strong>{{ " " }}<span class="sub">{{ SAID[step.state] }}</span>
        <p v-if="step.detail">{{ step.detail }}</p>
      </li>
    </ol>
    <RunOutputs :run="run" />
    <slot />
    <ul v-if="links.length" class="report-filters action-external-links" aria-label="See it elsewhere">
      <li v-for="link in links" :key="link.href"><a :href="link.href" rel="noreferrer">{{ link.label }}</a></li>
    </ul>
    <p v-if="stale" class="sub" role="status">This may be out of date, because the portal could not be reached. <button type="button" class="sk-button" data-size="sm" :disabled="asking" @click="check">Check run status</button></p>
    <p v-else-if="active" class="sub">This page keeps itself up to date. You can leave it: a notification tells you how the request ended.</p>
    <div class="report-filters run-progress-next">
      <a :href="runHref">Open run details</a>
      <button type="button" @click="$emit('again')">Request something else</button>
    </div>
  </div>
</template>

<style scoped>
.run-progress h4 { margin: 0 0 .75rem; font-size: 1.25rem; }
.run-progress ol { list-style: none; margin: 0 0 1rem; padding: 0; }
.run-progress ol > li { position: relative; padding: 0 0 1rem 2rem; overflow-wrap: anywhere; }
.run-progress ol > li:not(:last-child)::after { content: ""; position: absolute; inset-inline-start: .5rem; top: 1.35rem; bottom: -.15rem; width: 2px; background: var(--line-strong); }
.run-progress ol > li::before {
  content: ""; position: absolute; inset-inline-start: 0; top: .2rem; box-sizing: border-box; width: 1.1rem; height: 1.1rem;
  border: 2px solid var(--line-strong); border-radius: 50%; background: var(--card);
}
.run-progress li[data-step="done"]::before { background: var(--pass); border-color: var(--pass); }
.run-progress li[data-step="current"]::before { border-color: var(--accent); border-width: 5px; }
.run-progress li[data-step="stopped"]::before { background: var(--fail); border-color: var(--fail); border-radius: 3px; }
.run-progress li[data-step="todo"] > strong { color: var(--muted); font-weight: 400; }
.run-progress-next { align-items: center; }
.run-progress li p { margin: .2rem 0 0; max-width: 60ch; }
</style>
