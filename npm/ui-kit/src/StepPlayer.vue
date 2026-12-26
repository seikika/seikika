<script setup lang="ts" generic="S extends { title: string }">
import { computed, nextTick, ref } from "vue";

/**
 * Walks a reader through a sequence one step at a time, such as the stages of a migration. Every step is a
 * button, so a reader can jump, and Previous and Next walk in order. The slot draws the current step.
 */
interface Props {
  /** The steps in order. `title` names each one, and the slot gets the whole object. */
  steps: S[];
  /** What the sequence is, for its accessible name. */
  label: string;
}
const props = defineProps<Props>();
/** The current step's position, from 0. */
const current = defineModel<number>({ default: 0 });
defineSlots<{ default(scope: { step: S; index: number }): unknown }>();

const index = computed(() => Math.min(Math.max(current.value, 0), props.steps.length - 1));
const step = computed(() => props.steps[index.value]);
const buttons = ref<HTMLButtonElement[]>([]);

async function go(to: number, focus = false) {
  if (to < 0 || to >= props.steps.length) return;
  current.value = to;
  if (!focus) return;
  await nextTick();
  buttons.value[to]?.focus();
}
function onKey(event: KeyboardEvent) {
  const to = { ArrowRight: index.value + 1, ArrowLeft: index.value - 1, Home: 0, End: props.steps.length - 1 }[event.key];
  if (to === undefined) return;
  event.preventDefault();
  go(to, true);
}
</script>

<template>
  <section v-if="step" class="sk-steps" :aria-label="label">
    <ol class="sk-steps-list" @keydown="onKey">
      <li v-for="(s, i) in steps" :key="s.title">
        <button ref="buttons" type="button" :aria-current="i === index ? 'step' : undefined" :data-done="i < index || undefined" @click="go(i)">
          <span class="sk-steps-number">{{ i + 1 }}</span><span class="sk-steps-title">{{ s.title }}</span>
        </button>
      </li>
    </ol>
    <div class="sk-steps-body"><slot :step="step" :index="index" /></div>
    <div class="sk-steps-nav">
      <button type="button" class="sk-button" :disabled="index === 0" @click="go(index - 1)">Previous</button>
      <p role="status">Step {{ index + 1 }} of {{ steps.length }}: {{ step.title }}</p>
      <button type="button" class="sk-button" data-variant="primary" :disabled="index === steps.length - 1" @click="go(index + 1)">Next</button>
    </div>
  </section>
</template>
