<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import Badge from "@seikika/ui/components/Badge.vue";
import LevelBadge from "@seikika/ui/components/LevelBadge.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { ROLE } from "@seikika/ui/standard-role";

const tones = ["neutral", "accent", "success", "danger", "warning", "judged", "brand"] as const;
</script>

<template>
  <GuidePage kicker="Components" title="Badges and marks" lede="Small labels that classify. A Badge carries a tone; a LevelBadge carries a level; a RoleMark says whether a scorecard rates the work or a standard."
    :sections="[['badge', 'Badge'], ['level', 'LevelBadge'], ['role', 'RoleMark'], ['props', 'Props']]">
    <GuideSection id="badge" title="Badge" intro="@seikika/ui/components/Badge.vue · .sk-badge with data-tone and data-variant.">
      <Example caption="soft (default)"><Badge v-for="t in tones" :key="t" :tone="t">{{ t }}</Badge></Example>
      <div style="height: var(--space-3)" />
      <Example caption="outline"><Badge v-for="t in tones" :key="t" :tone="t" variant="outline">{{ t }}</Badge></Example>
      <div style="height: var(--space-3)" />
      <Example caption="count: compact numbers in rails and tabs"><Badge variant="count">7</Badge><Badge variant="count">1,647</Badge><Badge variant="count" tone="danger">3</Badge></Example>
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
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Component', 'Prop', 'Type', 'Default']" :code="[1, 2, 3]" :rows="[
        ['Badge', 'tone', 'neutral | accent | success | danger | warning | judged | brand', 'neutral'],
        ['Badge', 'variant', 'soft | outline | count', 'soft'],
        ['LevelBadge', 'level', 'string | null', '—'],
        ['RoleMark', 'role', 'standard | meta', '—'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
