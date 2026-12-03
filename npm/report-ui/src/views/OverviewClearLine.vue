<script setup lang="ts">
/** The overview's count of scorecards with no entity at none. Each clause is a part of the scorecard count in the header, so the parts add to it. */
import { hrefTo } from "../lib/nav";
import { enc } from "../lib/href";
import { title } from "../lib/rings";
import type { Row } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

defineProps<{ data: ReportData; attention: number; accounted: number; clean: number; below: readonly Row[]; hollow: readonly Row[]; unscored: number }>();
</script>

<template>
  <span>{{ attention ? "Of " + plural(accounted, "scorecard") + ", " + plural(attention, "has an entity at the none level", "have an entity at the none level") + ". " : "No scorecard has an entity at the none level. " }}<span
    v-if="clean && (attention || below.length || hollow.length)">{{ plural(clean, "has no entity at the none level", "have no entity at the none level") }}<span
      v-if="below.length">{{ " (" + plural(below.length, "of which still has entities below its top level", "of which still have entities below their top level") + ": " }}<template
        v-for="(r, i) in below" :key="r.name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a></template>{{ ")" }}</span>{{ ". " }}</span><span
    v-if="hollow.length" class="unjudged-n">{{ plural(hollow.length, "has no entity at the none level only because no agent has assessed it yet", "have no entity at the none level only because no agent has assessed them yet") + " (" }}<template
      v-for="(r, i) in hollow" :key="r.name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a></template>{{ "). " }}</span><template
    v-if="unscored">{{ plural(unscored, "is not scored yet", "are not scored yet") + ". " }}</template></span>
</template>
