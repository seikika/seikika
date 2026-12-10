<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Badge from "@seikika/ui/components/Badge.vue";
import LevelBadge from "@seikika/ui/components/LevelBadge.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import ShareBar from "@seikika/ui/components/ShareBar.vue";
import { ROLE } from "@seikika/ui/standard-role";

const tones = ["neutral", "accent", "success", "danger", "warning", "judged", "brand"] as const;
// Linguist's colours for a few languages, as a portal's Language entities carry them.
const languages = [
  { label: "Rust", share: 54.4, color: "#dea584" }, { label: "TypeScript", share: 6.2, color: "#3178c6" },
  { label: "Vue", share: 11.8, color: "#41b883" }, { label: "Python", share: 4.1, color: "#3572A5" },
  { label: "Shell", share: 3.9, color: "#89e051" }, { label: "JavaScript", share: 12.3, color: "#f1e05a" },
  { label: "CSS", share: 2.4, color: "#663399" }, { label: "Go", share: 1.6, color: "#00ADD8" }, { label: "HTML", share: 3.3 },
];
</script>

<template>
  <GuidePage kicker="Components" title="Badges and marks" lede="Small labels that classify. A Badge carries a tone; a LevelBadge carries a level; a RoleMark says whether a scorecard rates the work or a standard."
    :sections="[['badge', 'Badge'], ['level', 'LevelBadge'], ['role', 'RoleMark'], ['share', 'ShareBar'], ['props', 'Props']]">
    <GuideSection id="badge" title="Badge" intro="@seikika/ui/components/Badge.vue · .sk-badge with data-tone and data-variant.">
      <Example caption="soft (default)"><Badge v-for="t in tones" :key="t" :tone="t">{{ t }}</Badge></Example>
      <div style="height: var(--space-3)" />
      <Example caption="outline"><Badge v-for="t in tones" :key="t" :tone="t" variant="outline">{{ t }}</Badge></Example>
      <div style="height: var(--space-3)" />
      <Example caption="count: compact numbers in rails and tabs"><Badge variant="count">7</Badge><Badge variant="count">1,647</Badge><Badge variant="count" tone="danger">3</Badge></Example>
      <div style="height: var(--space-3)" />
      <Example caption="swatch: a category with a colour of its own, such as a language; the word still carries it"><Badge v-for="l in languages.slice(0, 5)" :key="l.label" :swatch="l.color" :tone="l.label === 'Rust' ? 'accent' : 'neutral'">{{ l.label }}</Badge></Example>
    </GuideSection>
    <GuideSection id="level" title="LevelBadge" intro="The level word in its medal ink. Use it in prose and tables; use the report's pill or medal where the level is the headline.">
      <Example><LevelBadge v-for="l in ['none', 'bronze', 'silver', 'gold', 'skipped']" :key="l" :level="l" /></Example>
    </GuideSection>
    <GuideSection id="role" title="RoleMark" intro="On every list or page that mixes standards with meta-standards. The word is the cue; the icon repeats it; the medal color stays the level.">
      <Example layout="stack">
        <p style="display: flex; gap: 8px; align-items: center; margin: 0"><RoleMark role="standard" /> {{ ROLE.standard.detail }}</p>
        <p style="display: flex; gap: 8px; align-items: center; margin: 0"><RoleMark role="meta" /> {{ ROLE.meta.detail }}</p>
      </Example>
    </GuideSection>
    <GuideSection id="share" title="ShareBar" intro="Parts of a whole, such as what a repository is written in: one bar, largest first, and a legend that carries every number in words. Parts past max fold into one; emphasis mutes all but one part.">
      <Example layout="stack">
        <ShareBar :parts="languages" label="Share of the code by language" :max="7" rest-label="Other languages" rest-href="#" />
        <ShareBar :parts="languages" label="Share of the code by language" :max="7" emphasis="Rust" />
      </Example>
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Component', 'Prop', 'Type', 'Default']" :code="[1, 2, 3]" :rows="[
        ['Badge', 'tone', 'neutral | accent | success | danger | warning | judged | brand', 'neutral'],
        ['Badge', 'variant', 'soft | outline | count', 'soft'],
        ['Badge', 'swatch', '#RGB | #RRGGBB (anything else draws no dot)', '—'],
        ['ShareBar', 'parts', '{ label, share, color?, href? }[]', '—'],
        ['ShareBar', 'label · max · restLabel · restHref · emphasis · bare', 'string · number · string · string · string · boolean', '— · 6 · Other · — · — · false'],
        ['LevelBadge', 'level', 'string | null', '—'],
        ['RoleMark', 'role', 'standard | meta', '—'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
