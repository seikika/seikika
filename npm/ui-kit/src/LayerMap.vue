<script setup lang="ts">
import { litCount, type Layer } from "./layer-map";

/**
 * A system as stacked layers of blocks, with the blocks that one feature uses lit. The lit blocks carry a mark
 * and a word for assistive technology, so colour only reinforces them. Hosts change `lit` as the reader picks.
 */
interface Props {
  /** The layers from top to bottom. */
  layers: Layer[];
  /** What the map shows, for its accessible name. */
  label: string;
  /** The ids of the blocks to light. Empty shows every block alike. */
  lit?: string[];
}
withDefaults(defineProps<Props>(), { lit: () => [] });
defineSlots<{ after?(scope: { layer: Layer }): unknown }>();
</script>

<template>
  <div class="sk-layers" role="group" :aria-label="label">
    <section v-for="layer in layers" :key="layer.id" class="sk-layer" :data-layer="layer.id" :data-dense="layer.dense || undefined">
      <header>
        <strong>{{ layer.label }}</strong>
        <span v-if="lit.length" class="sk-layer-count">{{ litCount(layer, lit) }}</span>
        <p v-if="layer.detail">{{ layer.detail }}</p>
      </header>
      <ul>
        <li v-for="block in layer.blocks" :key="block.id" :data-lit="lit.length ? lit.includes(block.id) : undefined">
          <span>{{ block.label }}</span>
          <small v-if="block.note">{{ block.note }}</small>
          <span v-if="lit.includes(block.id)" class="sk-sr">, used</span>
        </li>
      </ul>
      <slot name="after" :layer="layer" />
    </section>
  </div>
</template>
