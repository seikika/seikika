<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
import { tokens } from "../tokens";

const sizes = tokens("font.size").filter(t => !["body", "label", "title"].includes(t.path.split(".").pop()!));
const roles: Record<string, string> = { xs: "Caps labels, legends", sm: "Labels, table text, meta", md: "Body (the default)", lg: "Lead text, h3, brand bar", xl: "Sheet titles", "2xl": "h2: section titles", "3xl": "h1: page titles", "4xl": "Hero status, guide titles" };
const weights = tokens("font.weight");
const other = [...tokens("font.family"), ...tokens("font.line-height"), ...tokens("font.tracking"), ...tokens("measure")];
const sample = "Capped at bronze: Third-party actions pinned is fully met, but its top level is bronze, so the repository cannot rise until its owner adds a silver level. After that, four more standards need silver.";
</script>

<template>
  <GuidePage kicker="Foundations" title="Typography" lede="One system sans, used heavy and tight for headings and plain for reading, plus a system monospace for identifiers. No web fonts: the offline report must look the same as the portal."
    :sections="[['scale', 'Scale'], ['weights', 'Weights'], ['measure', 'Measure'], ['numbers', 'Numbers and code'], ['tokens', 'Tokens']]">
    <GuideSection id="scale" title="Scale" intro="Eight steps, from 12 to 36 pixels. Headings use weight 760 and display tracking; body text never goes below 13px.">
      <div v-for="t in sizes" :key="t.path" class="sg-scale-row">
        <code>{{ t.css }}</code><code>{{ t.value }}</code>
        <span :style="{ fontSize: `var(${t.css})`, fontWeight: parseInt(t.value) >= 20 ? 760 : 400, letterSpacing: parseInt(t.value) >= 20 ? 'var(--font-tracking-display)' : undefined, lineHeight: 1.2 }">{{ roles[t.path.split('.').pop()!] }}</span>
      </div>
    </GuideSection>
    <GuideSection id="weights" title="Weights">
      <div class="sg-grid" style="--sg-min: 180px">
        <div v-for="w in weights" :key="w.path" class="sg-persona"><span :style="{ fontWeight: w.value, fontSize: 'var(--font-size-2xl)' }">Aa 123</span><code>{{ w.css }} · {{ w.value }}</code><span class="sub">{{ w.description }}</span></div>
      </div>
    </GuideSection>
    <GuideSection id="measure" title="Measure" intro="Running text stops at 68 characters (measure.prose). theme.css applies it to every p, li, dd and summary inside .seikika-ui; tables, grids and the page header are exempt.">
      <DoDont do="Cap prose at the measure; let the table beside it take the width." dont="Let a paragraph run the width of a 1440px screen. The eye loses the next line.">
        <template #do><p style="margin: 0; max-inline-size: 42ch">{{ sample }}</p></template>
        <template #dont><p style="margin: 0; max-inline-size: none; white-space: nowrap; overflow: hidden; text-overflow: clip; width: 100%">{{ sample }}</p></template>
      </DoDont>
    </GuideSection>
    <GuideSection id="numbers" title="Numbers and code">
      <SpecTable :head="['Use', 'Style']" :rows="[
        ['Scores, counts and percentages in tables', 'font-variant-numeric: tabular-nums, so columns align'],
        ['Entity ids, rule ids, paths and commands', 'font.family.code at 0.92em of the surrounding text'],
        ['Caps labels (rail headings, table heads)', 'font.size.xs, weight 650, font.tracking.caps; never for sentences'],
      ]" />
      <p style="font-variant-numeric: tabular-nums">1,647 entities · 8,217 pass · 1,755 fail · <code>scorecard:maintainer-repo</code></p>
    </GuideSection>
    <GuideSection id="tokens" title="Tokens">
      <SpecTable :head="['Token', 'Value', 'Use']" :code="[0, 1]" :rows="other.map(t => [t.css, t.value, t.description])" />
    </GuideSection>
  </GuidePage>
</template>
