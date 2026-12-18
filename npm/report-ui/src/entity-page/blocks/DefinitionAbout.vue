<script setup lang="ts">
/**
 * What one scorecard or rule says, from the manifest: its title and description, why it exists, what
 * it rates and who owns it, then a scorecard's rules level by level, or a rule's check and fix. An
 * operator reads what an agent wrote without opening the manifest.
 */
import { computed } from "vue";
import { principalLabel } from "@seikika/ui/entity";
import { kindRole } from "@seikika/ui/standard-role";
import RichText from "../../components/RichText.vue";
import { enc } from "../../lib/href";
import { kindTitle } from "../../lib/kinds";
import { hrefTo } from "../../lib/nav";
import { title } from "../../lib/rings";
import { catalogEntityPath, kindListPath, trackPath } from "../../lib/routes";
import { hasBothRoles } from "../../lib/roles";
import { ruleTitle } from "../../lib/rules";
import type { Definition } from "../definition";
import type { BlockContext } from "../types";
import { panelRoute } from "../../lib/standard-panel";

const props = defineProps<{ ctx: Pick<BlockContext,"data" | "query"> & Partial<Pick<BlockContext,"summary">>; def: Definition }>();
const D = computed(() => props.ctx.data);
const card = computed(() => props.def.card);
const rated = computed(() => {
  if (card.value.trait) return { label: card.value.trait + " trait", href: undefined };
  const k = card.value.kind ?? "";
  const role = hasBothRoles(D.value) && kindRole(k, D.value.kinds) === "meta" ? "meta" : undefined;
  return { label: kindTitle(D.value, k), href: hrefTo(kindListPath(k, role, D.value.kinds)) };
});
const owner = computed(() => {
  const o = card.value.owner;
  if (!o) return null;
  return { label: principalLabel(o), href: props.ctx.summary?.kindOf[o] ? hrefTo(catalogEntityPath(D.value, o)) : undefined };
});
const track = computed(() => {
  const t = card.value.track;
  if (!t) return null;
  return { label: D.value.tracks?.[t]?.title || t, href: D.value.tracks?.[t] ? hrefTo(trackPath(D.value, t)) : undefined };
});
const related = (path: string) => hrefTo(panelRoute(path,{scope:props.ctx.query?.scope},"definition"));
const ruleHref = (rule: string) => related("rule/" + enc(props.def.name) + "/" + enc(rule));
const ruleName = (rule: string) => card.value.rules[rule]?.title || ruleTitle(props.def.name, rule);
const byLevel = computed(() => card.value.levels.map(level => ({
  level, rules: Object.keys(card.value.rules || {}).filter(r => card.value.rules[r].level === level),
})).filter(group => group.rules.length));
const rule = computed(() => props.def.kind === "rule" ? card.value.rules[props.def.rule] : undefined);
const links = computed(() => (rule.value ? rule.value.links : card.value.links) ?? []);
</script>

<template>
  <div class="entity-definition">
    <template v-if="def.kind === 'scorecard'">
      <p class="entity-definition-lead"><strong>{{ title(D, def.name) }}</strong><template v-if="card.description">. <RichText :text="card.description" :data="D" :self="def.name" /></template></p>
      <p v-if="card.rationale" class="entity-definition-why"><b>Why.</b> <RichText :text="card.rationale" :data="D" :self="def.name" /></p>
    </template>
    <template v-else-if="rule">
      <p class="entity-definition-lead"><strong>{{ ruleName(def.rule) }}</strong>: a <span class="entity-definition-level" :data-level="rule.level">{{ rule.level }}</span> rule of
        <a :href="related('scorecard/' + enc(def.name))">{{ title(D, def.name) }}</a>.</p>
      <p v-if="rule.rationale" class="entity-definition-why"><b>Why.</b> <RichText :text="rule.rationale" :data="D" /></p>
    </template>
    <dl class="entity-about-facts">
      <div><dt>Rates</dt><dd><a v-if="rated.href" :href="rated.href">{{ rated.label }}</a><template v-else>{{ rated.label }}</template><template v-if="card.appliesTo"> where <code>{{ card.appliesTo }}</code></template></dd></div>
      <div v-if="owner"><dt>Owner</dt><dd><a v-if="owner.href" :href="owner.href">{{ owner.label }}</a><template v-else>{{ owner.label }}</template></dd></div>
      <div v-if="track"><dt>Track</dt><dd><a v-if="track.href" :href="track.href">{{ track.label }}</a><template v-else>{{ track.label }}</template></dd></div>
      <div v-if="def.kind === 'scorecard'"><dt>Levels</dt><dd>{{ card.levels.join(" → ") }}</dd></div>
      <template v-if="rule">
        <div><dt>{{ rule.basis === "judged" ? "Judged" : "Check" }}</dt><dd><code v-if="rule.basis !== 'judged'">{{ rule.check }}</code><template v-else>by an agent against a rubric</template></dd></div>
        <div v-if="rule.fix"><dt>Fix</dt><dd><RichText :text="rule.fix" :data="D" /></dd></div>
      </template>
      <div v-if="links.length"><dt>Read more</dt><dd><template v-for="(link, i) in links" :key="link.url">{{ i ? " · " : "" }}<a :href="link.url" rel="noopener">{{ link.title || link.url }}</a></template></dd></div>
    </dl>
    <div v-if="def.kind === 'scorecard' && byLevel.length" class="entity-definition-rules">
      <div v-for="group in byLevel" :key="group.level">
        <h4><span class="entity-definition-level" :data-level="group.level">{{ group.level }}</span> needs</h4>
        <ul>
          <li v-for="r in group.rules" :key="r">
            <a :href="ruleHref(r)">{{ ruleName(r) }}</a>
            <span v-if="card.rules[r].rationale" class="sub"> — <RichText :text="card.rules[r].rationale" :data="D" /></span>
            <span v-if="card.rules[r].fix" class="entity-definition-fix"><b>Fix:</b> <RichText :text="card.rules[r].fix" :data="D" /></span>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>
