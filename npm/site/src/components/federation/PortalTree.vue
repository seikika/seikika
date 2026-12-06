<script setup lang="ts">
import { computed } from 'vue';
import { palette, teamTitle, type Result } from '../../lib/federation';

/** Portals as the federation sees them: who runs each, which packages it includes, and its health. */
const props = defineProps<{ result: Result; root?: string; depth?: number }>();
const color = computed(() => palette(props.result));
const roots = computed(() =>
  props.root ? [props.root] : props.result.order.filter((k) => !props.result.portals[k]?.parent));
const pkg = (key: string) => props.result.packages[key];
</script>

<template>
  <ul class="fed-tree">
    <li v-for="key in roots" :key="key">
      <div class="fed-portal">
        <div class="head">
          <span class="title">{{ result.portals[key].title }}</span>
          <span class="fed-chip" :data-c="color(result.portals[key].team)">{{ teamTitle(result, result.portals[key].owner) }}</span>
          <span v-if="result.portals[key].valid" class="fed-status" data-s="ok">✓ valid</span>
          <span v-else class="fed-status" data-s="error">✗ invalid ({{ result.portals[key].diagnostics.length }})</span>
          <span class="fed-muted">{{ result.portals[key].records }} records</span>
        </div>
        <div v-if="result.portals[key].includes.length" class="fed-chips" :aria-label="`Packages ${result.portals[key].title} includes`">
          <span v-for="i in result.portals[key].includes" :key="i.key" class="fed-chip" :data-c="color(i.owner)"
            :title="`${i.name}@${i.version}, owned by ${teamTitle(result, i.owner)}: ${pkg(i.key)?.description ?? ''}`">
            {{ i.name }}@{{ i.version }}
          </span>
        </div>
        <ul v-if="!result.portals[key].valid" class="fed-list">
          <li v-for="(d, n) in result.portals[key].diagnostics" :key="n">
            <div class="meta"><span class="fed-status" data-s="error">error</span><code>{{ d.code }}</code><code v-if="d.path">{{ d.path }}</code></div>
            <div>{{ d.message }}</div>
          </li>
        </ul>
      </div>
      <PortalTree v-for="child in result.portals[key].children" :key="child" :result="result" :root="child" />
    </li>
  </ul>
</template>
