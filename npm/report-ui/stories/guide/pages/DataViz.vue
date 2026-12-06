<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
import GoalBar from "../../../src/components/GoalBar.vue";
import KpiBar from "../../../src/components/KpiBar.vue";
import LevelBadge from "../../../src/components/LevelBadge.vue";
import LevelBar from "../../../src/components/LevelBar.vue";
import LevelPill from "../../../src/components/LevelPill.vue";
import MedalIcon from "../../../src/components/MedalIcon.vue";
import ProgressRing from "../../../src/components/ProgressRing.vue";
import TallyRing from "../../../src/components/TallyRing.vue";
import { tokens } from "../tokens";

const category = tokens("color.category");
const parts = [{ level: "none", n: 3 }, { level: "bronze", n: 9 }, { level: "silver", n: 14 }, { level: "gold", n: 12 }];
const hollow = [{ level: "none", n: 2 }, { level: "bronze", n: 30, hollow: true }, { level: "gold", n: 5 }];
</script>

<template>
  <GuidePage kicker="Foundations" title="Data visualization" lede="Seikika draws four things: levels, progress toward a target, comparisons between groups, and categories without order. Each has one chart form, and the form is the same on every page."
    :sections="[['levels', 'Levels'], ['progress', 'Progress'], ['compare', 'Comparison'], ['category', 'Categories'], ['honesty', 'Honesty rules']]">
      <GuideSection id="levels" title="Levels" intro="Ordinal: none, bronze, silver, gold. A stacked bar shows how many entities sit at each; the medal and the pill show one entity's level.">
        <div class="seikika-report" style="min-block-size: 0">
        <div class="sg-grid" style="--sg-min: 320px">
          <Example layout="stack" caption="Level bar: worst on the left, gold on the right. Segments are proportional and always labelled for screen readers.">
            <div><LevelBar :parts="parts" cls="lg" /></div>
          </Example>
          <Example caption="Medals and pills."><span><MedalIcon level="gold" :size="44" /><LevelBadge v-for="l in ['none', 'bronze', 'silver', 'gold']" :key="l" :level="l" /></span></Example>
          <Example layout="stack" caption="Not assessed by an agent yet: hatched, never drawn as a pass.">
            <div><LevelBar :parts="hollow" cls="lg" /></div>
            <span><LevelPill level="bronze" unassessed /></span>
          </Example>
        </div>
        </div>
      </GuideSection>
      <GuideSection id="progress" title="Progress" intro="A ring for one share of a whole; a goal bar when there is a target, with the target drawn as a tick.">
        <div class="seikika-report" style="min-block-size: 0">
        <div class="sg-grid" style="--sg-min: 320px">
          <Example caption="Rings at 0, 42 and 100 percent, and not scored."><span><ProgressRing v-for="p in [0, 42, 100]" :key="p" :pct="p" :size="56" /><ProgressRing :pct="null" :size="56" label="not scored" /></span></Example>
          <Example layout="stack" caption="Goal bars: below target, on target."><div><GoalBar state="" :pct="64" :target="80" big /><GoalBar state="on" :pct="100" :target="80" big /></div></Example>
          <Example layout="stack" caption="KPI bar with an unassessed share."><div><KpiBar :pct="62" label="62% pass, 20% only because no agent has assessed them yet" :hollow-pct="20" /></div></Example>
        </div>
        </div>
      </GuideSection>
      <GuideSection id="compare" title="Comparison" intro="Tally rings count factors ahead, at parity and behind a rival. Group standings use one level bar per group, sorted weakest first by default.">
        <div class="seikika-report" style="min-block-size: 0">
        <Example caption="Tally rings."><span><TallyRing :v="{ ahead: 4, parity: 1, behind: 1, unknown: 0 }" :n="6" :size="80" /><TallyRing :v="{ ahead: 2, parity: 0, behind: 1, unknown: 3 }" :n="6" :size="80" /></span></Example>
        </div>
      </GuideSection>
    <GuideSection id="category" title="Categories" intro="For federation sources and other unordered sets. Eight hues tuned to be distinguishable from each other and from the medal colors.">
      <div class="sg-ramp"><div v-for="(t, i) in category" :key="t.path" :style="{ background: t.value }"><span>source {{ i + 1 }}</span></div></div>
    </GuideSection>
    <GuideSection id="honesty" title="Honesty rules">
      <SpecTable :head="['Rule', 'Why']" :rows="[
        ['Start every bar at zero and every ring at twelve o\'clock.', 'Length is the only encoding a reader compares.'],
        ['Leave out-of-scope (skipped) entities out of the length.', 'They were never asked to pass.'],
        ['Draw unknown as hatched or dotted, never as a level color alone.', 'A missing assessment is not a result.'],
        ['Put the number beside the shape.', 'Shapes compare; numbers are what readers quote.'],
        ['No 3D, no gradients on data, no dual axes.', 'They distort length.'],
      ]" />
      <div style="height: var(--space-4)" />
      <DoDont do="Label the share in words beside the bar." dont="Color a number red without saying what it counts.">
        <template #do><span>38% at none · 3 of 8 workflows</span></template>
        <template #dont><span style="color: var(--color-danger); font-weight: 700; font-size: 1.6rem">38</span></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
