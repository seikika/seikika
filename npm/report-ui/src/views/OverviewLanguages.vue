<script setup lang="ts">
/**
 * What the code is written in, on the home page: the share of each language, as GitHub's language
 * bar counts it, how much of it the portal's profiles cover, and the languages whose files no
 * profile or exclusion covers, with the same counts as the Language list. Left out of a portal whose
 * manifest has no `languages` section (D01M9CRSW2S96VQCG91H9CDSGZN).
 */
import { computed } from "vue";
import Badge from "@seikika/ui/components/Badge.vue";
import ShareBar from "@seikika/ui/components/ShareBar.vue";
import { formatShare } from "@seikika/ui/share-bar";
import { languageMark, languageParts, languagesHref, type LanguageMark } from "../lib/languages";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport }>();
const parts = computed(() => languageParts(props.data));
const total = computed(() => (props.data.catalog.Language ?? []).length);
const all = computed(() => languagesHref(props.data));
// Languages with files no policy says anything about, most files first.
const uncovered = computed(() => (props.data.catalog.Language ?? [])
  .map(id => ({ mark: languageMark(props.data, id), fields: props.data.entities?.[id]?.fields ?? {} }))
  .filter((l): l is { mark: LanguageMark; fields: Record<string, unknown> } => Boolean(l.mark) && l.fields.profiled !== true && Number(l.fields.ungovernedFiles) > 0)
  .map(l => ({ ...l.mark, files: Number(l.fields.ungovernedFiles), all: Number(l.fields.files) || 0 }))
  .sort((a, b) => b.files - a.files || a.label.localeCompare(b.label)));
const uncoveredFiles = computed(() => uncovered.value.reduce((n, l) => n + l.files, 0));
const profiledIds = computed(() => (props.data.catalog.Language ?? []).filter(id => props.data.entities?.[id]?.fields?.profiled === true));
const profiled = computed(() => profiledIds.value.length);
// The share of the code in a language with a profile: what the portal already checks.
const covered = computed(() => Math.min(100, Math.round(profiledIds.value.reduce((n, id) => n + (languageMark(props.data, id)?.share ?? 0), 0) * 10) / 10));
// Languages with no profile and nothing to cover: every file excluded, generated or vendored.
const leftOut = computed(() => (props.data.catalog.Language ?? []).filter(id => {
  const f = props.data.entities?.[id]?.fields ?? {};
  return f.coverage === "left out" || (f.coverage === undefined && f.profiled === false && Number(f.ungovernedFiles) === 0);
}).length);
const fileCount = (l: { files: number; all: number }) => l.all > l.files ? fmt(l.files) + " of " + plural(l.all, "file") : plural(l.files, "file");
</script>

<template>
  <section v-if="parts.length" class="ov-languages" aria-labelledby="ov-languages-h">
    <div class="head"><h2 id="ov-languages-h">What is the code written in?</h2><a :href="all">{{ "All " + plural(total, "language") + " →" }}</a></div>
    <ShareBar :parts="parts" label="Share of the code by language" :max="7" rest-label="Other languages" :rest-href="all" />
    <p class="sub ov-languages-note">Share of programming and markup bytes, as GitHub's language bar counts them; generated, vendored and documentation files are left out.</p>
    <p v-if="profiled" class="ov-languages-covered">
      <b>{{ "Profiles cover " + formatShare(covered) + " of the code." }}</b>
      {{ " " + fmt(profiled) + " " + (profiled === 1 ? "language has a profile" : "languages have a profile") + " that names the tools and standards that check it." }}
    </p>
    <p v-else class="ov-languages-covered"><b>No language has a profile yet.</b> A profile names the tools and standards that check a language.</p>
    <p v-if="uncovered.length" class="ov-languages-gap">
      <b>{{ "Still uncovered: " + plural(uncoveredFiles, "file") + " in " + plural(uncovered.length, "language") + "." }}</b>
      {{ " Generated, vendored and excluded files are not counted" + (leftOut ? "; " + plural(leftOut, "language") + (leftOut === 1 ? " has" : " have") + " no other files, so " + (leftOut === 1 ? "it needs" : "they need") + " no profile." : ".") }}
    </p>
    <ul v-if="uncovered.length" class="ov-languages-list" aria-label="Languages no profile covers">
      <li v-for="l in uncovered.slice(0, 12)" :key="l.id"><Badge :swatch="l.color"><a :href="l.href">{{ l.label }}</a>{{ " · " + fileCount(l) }}</Badge></li>
      <li v-if="uncovered.length > 12"><a :href="all">{{ fmt(uncovered.length - 12) + " more →" }}</a></li>
    </ul>
    <p v-else-if="profiled" class="ov-languages-gap">Every language with files in the checkout has a profile, or is excluded with a reason.</p>
  </section>
</template>

<style scoped>
.ov-languages { display: grid; gap: 10px; margin-bottom: 28px; }
.ov-languages .head { margin-bottom: 0; }
.ov-languages-note, .ov-languages-gap, .ov-languages-covered { margin: 0; }
.ov-languages-list { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
.ov-languages-list .sk-badge { font-weight: var(--font-weight-medium); }
.ov-languages-list a { color: inherit; }
.ov-languages-list a, .ov-languages .head a { display: inline-flex; align-items: center; min-height: 24px; min-width: 24px; }
</style>
