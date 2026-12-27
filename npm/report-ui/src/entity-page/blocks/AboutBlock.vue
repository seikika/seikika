<script setup lang="ts">
/**
 * What a scorecard or rule entity is, from its own definition, with what its kind is as a quiet note;
 * for other kinds, what the kind is (its `display.about`, else its description). Then where this entity sits:
 * its kind and how many share it, the scorecards that rate it, and the ones it is out of scope for.
 * Their tracks are listed with the entity's campaigns (`context`). A public catalog shows no
 * scorecards.
 */
import { computed } from "vue";
import { hrefTo } from "../../lib/nav";
import { enc } from "../../lib/href";
import RichText from "../../components/RichText.vue";
import { kindCount, kindTitle } from "../../lib/kinds";
import { scoredNothing } from "../../lib/levels";
import { title } from "../../lib/rings";
import { kindListPath } from "../../lib/routes";
import { entitySide } from "../../lib/roles";
import { isComparative } from "../../lib/rules";
import { aboutOf } from "../about";
import { definitionOf } from "../definition";
import DefinitionAbout from "./DefinitionAbout.vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const about = computed(() => aboutOf(props.ctx, props.params));
// A scorecard or rule says what it is itself; what every scorecard is becomes a note under it.
const definition = computed(() => definitionOf(props.ctx));
// The kind links to the list that holds this entity, as the breadcrumb does.
const role = computed(() => entitySide(props.ctx.data, props.ctx.id, props.ctx.kind));
const members = computed(() => props.ctx.data.catalog?.[props.ctx.kind]?.length ?? 0);
const cards = computed(() => {
  const D = props.ctx.data;
  if (D.publicCatalog) return { rating: [], skipped: [], silent: [] };
  const named = Object.keys(D.scorecards || {}).filter(n => D.scores?.[n]?.[props.ctx.id] && !isComparative(D, n));
  const rating = named.filter(n => D.scores[n][props.ctx.id].level !== "skipped");
  const outside = named.filter(n => !rating.includes(n));
  return { rating, skipped: outside.filter(n => !scoredNothing(D, n)), silent: outside.filter(n => scoredNothing(D, n)) };
});
</script>

<template>
  <DefinitionAbout v-if="definition" :ctx="ctx" :def="definition" />
  <p class="entity-about" :class="{ 'entity-about-note': definition }"><b>{{ kindTitle(ctx.data, ctx.kind) }}.</b> <RichText v-if="about.text" :text="about.text" />
    <a v-if="about.link" :href="about.link" rel="noopener">Read more</a></p>
  <dl class="entity-about-facts">
    <div><dt>Kind</dt><dd><a :href="hrefTo(kindListPath(ctx.kind, role, ctx.data.kinds))">{{ kindTitle(ctx.data, ctx.kind) }}</a><template v-if="members > 1"> · one of {{ kindCount(ctx.data, ctx.kind, members) }}</template></dd></div>
    <div v-if="cards.rating.length"><dt>Rated by</dt><dd><template v-for="(n, i) in cards.rating" :key="n">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(n))">{{ title(ctx.data, n) }}</a></template></dd></div>
    <div v-if="cards.skipped.length"><dt>Outside scope</dt><dd><template v-for="(n, i) in cards.skipped" :key="n">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(n))">{{ title(ctx.data, n) }}</a></template></dd></div>
    <div v-if="cards.silent.length"><dt>No results yet</dt><dd><template v-for="(n, i) in cards.silent" :key="n">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(n))">{{ title(ctx.data, n) }}</a></template></dd></div>
  </dl>
</template>
