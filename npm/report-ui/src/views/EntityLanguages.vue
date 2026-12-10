<script setup lang="ts">
/**
 * What an entity is written in, beside its kind in the page header: a unit's languages, or those of
 * the unit a crate or package is, most bytes first, each in its Linguist colour and linked to its page.
 * A language says its own share of the code instead. Below them, the tools the primary
 * language's profile names, so a crate's owner sees what is meant to check it without leaving the
 * page; whether each ran for this crate is the scorecards' answer, further down.
 */
import { computed } from "vue";
import Badge from "@seikika/ui/components/Badge.vue";
import { formatShare, safeColor } from "@seikika/ui/share-bar";
import { languageMark, writtenIn } from "../lib/languages";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; id: string; kind: string }>();
const own = computed(() => props.kind === "Language" ? languageMark(props.data, props.id) : undefined);
const written = computed(() => own.value ? undefined : writtenIn(props.data, props.id));
const LIMIT = 6;
// "rustfmt (formatter, file)" as the profile lists it, read as the tool and its role.
const checks = computed(() => {
  const primary = written.value?.primary;
  const tools = primary ? props.data.entities?.[primary]?.fields?.tools : undefined;
  if (!Array.isArray(tools)) return [];
  return tools.filter((t): t is string => typeof t === "string").map(t => {
    const m = /^(.+?) \(([^,)]+)/.exec(t);
    return m ? { tool: m[1], role: m[2] } : { tool: t, role: "" };
  });
});
const primaryMark = computed(() => written.value?.primary ? languageMark(props.data, written.value.primary) : undefined);
</script>

<template>
  <div v-if="own" class="entity-languages">
    <i v-if="safeColor(own.color)" class="sk-swatch" :style="{ background: safeColor(own.color) }" aria-hidden="true"></i>
    <span><b>{{ own.share ? formatShare(own.share) : "Not counted" }}</b>{{ own.share ? " of the code" : " in the share of code" }}</span>
  </div>
  <div v-else-if="written" class="entity-languages">
    <span class="sub">Written in</span>
    <a v-for="l in written.languages.slice(0, LIMIT)" :key="l.id" :href="l.href" class="entity-language"
      :aria-label="l.label + (l.id === written.primary ? ', primary language' : '')">
      <Badge :swatch="l.color" :tone="l.id === written.primary ? 'accent' : 'neutral'">{{ l.label }}</Badge>
    </a>
    <span v-if="written.languages.length > LIMIT" class="sub">{{ "and " + (written.languages.length - LIMIT) + " more" }}</span>
    <a v-if="written.unit" :href="written.unit.href" class="sub">its unit →</a>
  </div>
  <p v-if="written && checks.length && primaryMark" class="entity-language-checks">
    <span class="sub">{{ "Its " }}<a :href="primaryMark.href">{{ primaryMark.label + " profile" }}</a>{{ " names" }}</span>
    <template v-for="(c, i) in checks" :key="c.tool + i">{{ i ? " · " : " " }}<b>{{ c.tool }}</b><span v-if="c.role" class="sub">{{ " " + c.role }}</span></template>
  </p>
</template>

<style scoped>
.entity-languages { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-top: 6px; }
/* Each link is at least 24px square, the WCAG 2.2 target size. */
.entity-language, .entity-languages > a, .entity-language-checks a { display: inline-flex; align-items: center; min-height: 24px; min-width: 24px; }
.entity-language { text-decoration: none; }
.entity-language .sk-badge { text-decoration: underline; text-decoration-color: var(--color-line-strong); text-underline-offset: 2px; }
.entity-language-checks { margin: 6px 0 0; }
.entity-language:hover .sk-badge, .entity-language:focus-visible .sk-badge { text-decoration: underline; }
</style>
