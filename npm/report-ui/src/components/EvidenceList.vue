<script setup lang="ts">
/**
 * A rule's evidence, the first three items open and the rest behind a disclosure (`evidenceEl`).
 * `sameAs` names the rule above with the same evidence, so it is not repeated.
 */
import { computed } from "vue";

const props = defineProps<{ items: readonly unknown[]; sameAs?: string | null; /** The page of what an item names, where it has one. */ linkOf?: (item: string) => string | undefined }>();
const SHOW = 3;
const text = (i: unknown) => typeof i === "string" ? i : JSON.stringify(i);
const off = (i: unknown) => typeof i === "string" ? /^no data from connector (\S+)$/.exec(i)?.[1] : undefined;
const href = (i: unknown) => typeof i === "string" ? props.linkOf?.(i) : undefined;
const folded = computed(() => props.items.length > SHOW + 1);
</script>

<template>
  <template v-if="items.length">
    <p v-if="sameAs" class="sub">{{ "Evidence: the same as for " + sameAs + ", above." }}</p>
    <ul v-else-if="!folded" class="evidence">
      <template v-for="(item, i) in items" :key="i">
        <li v-if="off(item)" class="sub">Not measured: the <code>{{ off(item) }}</code> connector did not run in this build, so the facts this check reads are missing.</li>
        <li v-else><a v-if="href(item)" :href="href(item)"><code>{{ text(item) }}</code></a><code v-else>{{ text(item) }}</code></li>
      </template>
    </ul>
    <div v-else class="evidence">
      <ul>
        <template v-for="(item, i) in items.slice(0, SHOW)" :key="i">
          <li v-if="off(item)" class="sub">Not measured: the <code>{{ off(item) }}</code> connector did not run in this build, so the facts this check reads are missing.</li>
          <li v-else><a v-if="href(item)" :href="href(item)"><code>{{ text(item) }}</code></a><code v-else>{{ text(item) }}</code></li>
        </template>
      </ul>
      <details>
        <summary>{{ "Show " + (items.length - SHOW) + " more" }}</summary>
        <ul>
          <template v-for="(item, i) in items.slice(SHOW, 50)" :key="i">
            <li v-if="off(item)" class="sub">Not measured: the <code>{{ off(item) }}</code> connector did not run in this build, so the facts this check reads are missing.</li>
            <li v-else><a v-if="href(item)" :href="href(item)"><code>{{ text(item) }}</code></a><code v-else>{{ text(item) }}</code></li>
          </template>
          <li v-if="items.length > 50">{{ "… and " + (items.length - 50) + " more" }}</li>
        </ul>
      </details>
    </div>
  </template>
</template>
