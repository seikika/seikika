<script setup lang="ts">
/** Rows the core picked from the entity, such as its most complex functions (`table`). */
import { computed } from "vue";
import type { BlockContext } from "../types";

interface Cell { text: string; link?: string }
const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const columns = computed(() => (Array.isArray(props.params.columns) ? props.params.columns : []).map(c => String(c ?? "")));
/** A link from another portal's report is only followed when it is a web address. */
const web = (link: unknown) => typeof link === "string" && /^https?:\/\//.test(link) ? link : undefined;
const rows = computed(() => (Array.isArray(props.params.rows) ? props.params.rows : []).map(row =>
  (Array.isArray(row) ? row : []).map((cell): Cell => ({ text: String(cell?.text ?? ""), link: web(cell?.link) }))));
const total = computed(() => typeof props.params.total === "number" ? props.params.total : rows.value.length);
const caption = computed(() => typeof props.params.caption === "string" ? props.params.caption : undefined);
const empty = computed(() => typeof props.params.empty === "string" ? props.params.empty : "Nothing matches.");
</script>

<template>
  <div class="block-table">
    <p v-if="!rows.length" class="sub">{{ empty }}</p>
    <div v-else class="table-scroll">
      <table class="cmp">
        <caption v-if="caption">{{ caption }}</caption>
        <thead><tr><th v-for="(label, i) in columns" :key="i" scope="col">{{ label }}</th></tr></thead>
        <tbody>
          <tr v-for="(row, r) in rows" :key="r">
            <td v-for="(cell, c) in row" :key="c"><a v-if="cell.link" :href="cell.link" rel="noopener">{{ cell.text }}</a><template v-else>{{ cell.text }}</template></td>
          </tr>
        </tbody>
      </table>
    </div>
    <p v-if="total > rows.length" class="sub">Showing {{ rows.length }} of {{ total }}.</p>
  </div>
</template>
