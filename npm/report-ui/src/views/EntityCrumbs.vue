<script setup lang="ts">
/** An entity page's breadcrumb: the catalog, the entity's kind, the entity. */
import { readDecision } from "../lib/verification";
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { modelPart, roleForEntity } from "@seikika/ui/standard-role";
import { entitySide, hasBothRoles } from "../lib/roles";
import { kindList, kindListPath } from "../lib/routes";
import { entityLabel } from "../lib/explore";
import { entityNamer } from "../lib/entity-relations";
import { kindTitle } from "../lib/kinds";
import { shortId } from "../lib/rings";
import { modelTitle, useWorkspace } from "../lib/workspace";
import type { Summary } from "../lib/summary";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; summary: Summary; id: string }>();
const workspace = useWorkspace();
const kind = computed<string | undefined>(() => props.summary.kindOf[props.id]);
// An entity of the portal's own model lives in the meta-catalog.
const side = computed(() => entitySide(props.data, props.id, kind.value));
const meta = computed(() => side.value === "meta");
// A standard's track, campaign or rubric sits under that list, not in the catalog, which leaves its kind out.
const standardList = computed(() => side.value === "standard" && kind.value ? kindList(kind.value, props.data.kinds) : undefined);
// A standard's scorecard sits under the standards' scorecards, as the rail and its side list show it.
const standardCard = computed(() => hasBothRoles(props.data) && modelPart(kind.value, props.data.kinds) === "scorecard"
  && roleForEntity(props.data as Parameters<typeof roleForEntity>[0], props.id) === "standard");
// A language reads as Linguist names it, `C++` rather than its id's `c++`, as its heading does.
const last = computed(() => {
  const decision = !props.data.publicCatalog && readDecision(props.data.entities?.[props.id]?.fields);
  if (decision) return decision.subject;
  const name = kind.value === "Language" ? props.data.entities?.[props.id]?.fields?.name : undefined;
  if (typeof name === "string" && name.trim()) return name;
  // The same name as the page's heading, when it has one.
  const label = entityLabel(props.data, props.id);
  return label === props.id ? entityNamer(props.data)(props.id) ?? shortId(props.id) : label;
});
</script>

<template>
  <nav v-if="standardCard" class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('scorecards')">Scorecards</a>{{ " / " + last }}</nav>
  <nav v-else-if="standardList && kind" class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(standardList)">{{ kindTitle(data, kind) }}</a>{{ " / " + last }}</nav>
  <nav v-else class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(meta ? 'catalog?role=meta' : 'catalog')">{{ meta ? modelTitle(workspace()) : "Catalog" }}</a><span v-if="kind">{{ " / " }}<a :href="hrefTo(kindListPath(kind, meta ? 'meta' : undefined, data.kinds))">{{ kindTitle(data, kind) }}</a></span>{{ " / " + last }}</nav>
</template>
