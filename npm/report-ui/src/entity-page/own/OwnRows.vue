<script setup lang="ts">
/** A list of entities in an own section, each linked to its page, with its weakest level. */
import { keptInPlace } from "@seikika/ui/place";
import LevelBadge from "../../components/LevelBadge.vue";
import { hrefTo } from "../../lib/nav";
import { fmt } from "../../lib/words";
import type { OwnRow } from "./own";

const props = withDefaults(defineProps<{ rows: OwnRow[]; title: string; empty?: string; limit?: number; more?: string }>(), { empty: "", limit: 40, more: "" });
/** Going back finds the list as long as the reader made it. */
const all = keptInPlace("all " + props.title, false);
</script>

<template>
  <div class="own-rows">
    <h3>{{ title }} <small v-if="rows.length">{{ fmt(rows.length) }}</small></h3>
    <p v-if="!rows.length && empty" class="sub">{{ empty }}</p>
    <ul v-else-if="rows.length">
      <li v-for="row in all ? rows : rows.slice(0, limit)" :key="row.id">
        <a v-if="row.href" :href="row.href">{{ row.label }}</a><span v-else>{{ row.label }}</span>
        <span v-if="row.note" class="sub">{{ " · " + row.note }}</span>
        <LevelBadge v-if="row.level" :level="row.level" />
      </li>
    </ul>
    <p v-if="rows.length > limit" class="sub"><a v-if="more" :href="hrefTo(more)">{{ fmt(rows.length - limit) }} more</a><button v-else type="button" class="sk-button" data-size="sm" :aria-expanded="all" @click="all = !all">{{ all ? "Show fewer" : `Show all ${fmt(rows.length)}` }}</button></p>
  </div>
</template>

<style scoped>
.own-rows h3 { margin: 0 0 6px; font-size: 1rem; }
.own-rows h3 small { color: var(--muted); font-weight: 400; }
.own-rows ul { list-style: none; margin: 0 0 12px; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 18rem), 1fr)); column-gap: 24px; }
.own-rows li { min-width: 0; overflow-wrap: anywhere; display: flex; min-height: 28px; gap: 6px; align-items: baseline; padding: 2px 0; }
.own-rows li .sub { flex: none; }
.own-rows li .lvl { margin-left: auto; }
</style>
