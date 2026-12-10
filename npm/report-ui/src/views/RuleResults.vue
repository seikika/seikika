<script setup lang="ts">
/**
 * One entity's rules on one scorecard (`rulesFor`): what fails with its fix and evidence, the rules
 * further up folded, then the passes by level. Evidence repeated from a rule above is named, not shown.
 */
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import EvidenceList from "../components/EvidenceList.vue";
import LevelBadge from "../components/LevelBadge.vue";
import RichText from "../components/RichText.vue";
import RuleLink from "../components/RuleLink.vue";
import RuleProvenance from "../components/RuleProvenance.vue";
import WhyBlock from "../components/WhyBlock.vue";
import { unrunIn } from "../lib/bars";
import { basisOf } from "../lib/basis";
import { levelName } from "../lib/campaigns";
import { evidenceItems, noReviewYet, outcomeText } from "../lib/entity-scores";
import { ruleTitle } from "../lib/rules";
import { fixFor as fixText } from "../lib/standing";
import { firstSentence, plural } from "../lib/words";
import type { ReportData, RuleDef, Score, ScorecardDef } from "../types";

/** `noPasses`: leave the passing rules out, where a ladder beside the results already lists them. */
const props = defineProps<{ data: ReportData; sc: ScorecardDef; score: Score; scName?: string | null; unjudged?: boolean; id?: string; noPasses?: boolean }>();

type Rule = Partial<RuleDef>;
interface Shown { name: string; outcome: string; rule: Rule; shown: string; cls: string; items: unknown[]; sameAs: string | null }
type Main = (Shown & { unassessed: false }) | { name: string; rule: Rule; unassessed: true };
interface Pass { name: string; basis: "measured" | "judged"; judged: boolean; title: string }

// WhyBlock reads a null link title as absent, as `whyEl` did.
const why = (rule: Rule) => rule as { rationale?: string; links?: readonly { url?: string; title?: string }[] };
const fixFor = (text: string) => fixText(text, props.id);
const text = (i: unknown) => typeof i === "string" ? i : JSON.stringify(i);
/** A judged rule with no review yet is drawn as unknown, not as a failure. */
const ruleClass = (e: Shown) => e.shown === "awaiting review" ? "unassessed" : e.outcome;
const rank = (o: string) => o === "fail" ? 0 : o === "unknown" ? 1 : o === "waived" ? 2 : o === "skipped" ? 3 : 4;

const view = computed(() => {
  const { sc, score, scName } = props;
  const order = sc.levels || [];
  const rules = Object.entries(score.rules || {});
  rules.sort((a, b) => {
    const la = order.indexOf(((sc.rules || {})[a[0]] || {}).level);
    const lb = order.indexOf(((sc.rules || {})[b[0]] || {}).level);
    return rank(a[1]) - rank(b[1]) || la - lb || a[0].localeCompare(b[0]);
  });
  const passed: Record<string, Pass[]> = {};
  let npass = 0;
  // Evidence shown once: a later rule with the same items names the first one instead.
  const seen: Record<string, string> = {};
  const sameAs = (items: unknown[], label: string) => {
    if (!items.length) return null;
    const key = items.map(text).join("\n");
    if (seen[key]) return seen[key];
    seen[key] = label;
    return null;
  };
  const nextIdx = order.indexOf(score.level) + 1;
  const main: Main[] = [];
  const later: Shown[] = [];
  const laterLevels = new Set<string>();
  for (const [n, o] of rules) {
    const rule: Rule = (sc.rules && sc.rules[n]) || {};
    if (o === "pass" && props.unjudged && basisOf(rule) === "judged") {
      main.push({ name: n, rule, unassessed: true });
      continue;
    }
    if (o === "pass") {
      const lv = rule.level || "";
      (passed[lv] = passed[lv] || []).push({ name: n, basis: basisOf(rule), judged: basisOf(rule) === "judged", title: scName ? "" : rule.rationale || rule.fix || rule.check || "" });
      npass++;
      continue;
    }
    const items = evidenceItems(score, n);
    const awaiting = noReviewYet(rule, items);
    const shown = sc.trait && o === "unknown" && !awaiting ? "unknown" : outcomeText(o, awaiting);
    const entry: Shown = {
      name: n, outcome: o, rule, shown, items,
      cls: "outcome " + (shown === "awaiting review" || o === "unknown" ? "unknown" : o),
      sameAs: sameAs(items, scName ? "“" + ruleTitle(scName, n) + "”" : n),
    };
    if (rule.level && order.indexOf(rule.level) > nextIdx) {
      laterLevels.add(rule.level);
      later.push(entry);
    } else main.push({ ...entry, unassessed: false });
  }
  const further = order.filter(lv => laterLevels.has(lv));
  const passes = order.concat([""]).filter(lv => passed[lv]).map(lv => {
    const all = Object.keys(sc.rules || {}).filter(n => (sc.rules[n].level || "") === lv && score.rules[n] !== "skipped").length;
    return { level: lv, items: passed[lv], all };
  });
  return { main, later, further, npass, passes, withheld: unrunIn(sc, score).length > 0 };
});
</script>

<template>
  <div>
    <template v-for="e in view.main" :key="e.name">
      <div v-if="e.unassessed" class="rule unassessed">
        <div style="display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center">
          <h4 class="rn"><RuleLink v-if="scName" :card="scName" :rule="e.name" shown /><template v-else>{{ e.name }}</template></h4>
          <code v-if="scName" class="rid">{{ e.name }}</code>
          <span class="outcome unknown" style="margin:0">awaiting review</span>
          <RuleProvenance v-if="scName" :data="data" :card="scName" :rule="e.name" :score="score" awaiting-review />
          <BasisBadge basis="judged" />
          <span v-if="e.rule.level" class="sub">{{ "not counted toward " + e.rule.level + " yet" }}</span>
        </div>
        <div class="fix">No agent has assessed this entity, so this rule has not been reviewed. It is not a pass.</div>
        <WhyBlock :def="why(e.rule)" />
      </div>
      <div v-else :class="'rule ' + ruleClass(e)">
        <div style="display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center">
          <h4 class="rn"><RuleLink v-if="scName" :card="scName" :rule="e.name" shown /><template v-else>{{ e.name }}</template></h4>
          <code v-if="scName" class="rid">{{ e.name }}</code>
          <span :class="e.cls" style="margin:0">{{ e.shown }}</span>
          <RuleProvenance v-if="scName" :data="data" :card="scName" :rule="e.name" :score="score" />
          <BasisBadge :basis="basisOf(e.rule)" />
          <span v-if="e.rule.level" class="sub">{{ "needed for " + e.rule.level }}</span>
        </div>
        <div v-if="e.outcome === 'unknown'" class="fix"><b>Next: </b>{{ sc.trait ? "Check the subject's collected evidence and the rule inputs, then run " : "This check was not run, so there is no evidence to fix. Run it, then " }}<code>seikika report</code> again.</div>
        <div v-else-if="e.rule.fix" class="fix"><b>Fix: </b><RichText :text="fixFor(e.rule.fix)" /></div>
        <WhyBlock v-if="e.outcome !== 'unknown'" :def="why(e.rule)" />
        <EvidenceList :items="e.items" :same-as="e.sameAs" />
      </div>
    </template>
    <template v-if="view.later.length">
      <div class="later-h">{{ "Further up: " + plural(view.later.length, "more rule") + " needed for " + view.further.join(" and ") + ". Open one for its fix and evidence." }}</div>
      <details v-for="e in view.later" :key="e.name" :class="'rule rule-c ' + ruleClass(e)">
        <summary>
          <span class="rn">{{ scName ? ruleTitle(scName, e.name) : e.name }}</span>
          <span :class="e.cls" style="margin:0">{{ e.shown }}</span>
          <BasisBadge :basis="basisOf(e.rule)" in-control />
          <span class="sub">{{ "needed for " + e.rule.level }}</span>
          <span v-if="e.outcome !== 'unknown' && e.rule.rationale" class="rwhy">{{ "Why: " + firstSentence(e.rule.rationale).replace(/`/g, "") }}</span>
        </summary>
        <div v-if="scName" class="sub">Rule page: <RuleLink :card="scName" :rule="e.name" shown />{{ " " }}<code class="rid">{{ e.name }}</code>
          <RuleProvenance :data="data" :card="scName" :rule="e.name" :score="score" />
        </div>
        <div v-if="e.outcome === 'unknown'" class="fix"><b>Next: </b>{{ sc.trait ? "Check the subject's collected evidence and the rule inputs, then run " : "This check was not run, so there is no evidence to fix. Run it, then " }}<code>seikika report</code> again.</div>
        <div v-else-if="e.rule.fix" class="fix"><b>Fix: </b><RichText :text="fixFor(e.rule.fix)" /></div>
        <WhyBlock v-if="e.outcome !== 'unknown'" :def="why(e.rule)" />
        <EvidenceList :items="e.items" :same-as="e.sameAs" />
      </details>
    </template>
    <template v-if="view.npass && !noPasses">
      <div v-if="view.withheld" class="later-h">Rules that ran. These are not a medal.</div>
      <div v-else class="sub" style="margin-top:10px">{{ plural(view.npass, "check passes", "checks pass") + (scName ? " · Open a check for evidence." : "") }}</div>
      <div v-for="p in view.passes" :key="p.level" class="passes">
        <span v-if="view.withheld" class="sub">{{ (p.level ? levelName(p.level) : "Other") + " rules that ran" }}</span>
        <LevelBadge v-else-if="p.level" :level="p.level" />
        <em>{{ view.withheld ? String(p.items.length) : p.items.length === p.all ? "all " + p.all + " met" : p.items.length + " of " + p.all }}</em>
        <div v-for="x in p.items" :key="x.name" class="pass-rule" :class="{ judged: x.judged }" :title="x.title"><RuleLink v-if="scName" :card="scName" :rule="x.name" /><template v-else>{{ x.name }}</template>{{ " " }}<BasisBadge :basis="x.basis" mini="tip" />
          <RuleProvenance v-if="scName" :data="data" :card="scName" :rule="x.name" :score="score" />
        </div>
      </div>
    </template>
  </div>
</template>
