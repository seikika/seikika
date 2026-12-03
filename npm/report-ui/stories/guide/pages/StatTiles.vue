<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import DoDont from "../DoDont.vue";
import StatTile from "@seikika/ui/components/StatTile.vue";
import ReportContent from "../../../src/ReportContent.vue";
import { ring } from "../../../src/lib/rings";
</script>

<template>
  <GuidePage kicker="Components" title="Stat tiles" lede="The four numbers an executive remembers. A tile says what was counted and against what, and links to the detail."
    :sections="[['tiles', 'Tiles'], ['usage', 'Usage'], ['props', 'Props']]">
    <GuideSection id="tiles" title="Tiles" intro="Wrap tiles in .sk-stats for an even, responsive row.">
      <div class="sk-stats seikika-report" style="min-block-size: 0">
        <StatTile label="Checks passing" value="79%" detail="8,217 of 10,397 checks; 349 not assessed." tone="success" href="#tiles"><template #visual><ReportContent as="span" :build="() => ring(79, { size: 44 })" /></template></StatTile>
        <StatTile label="At the top level" value="670" detail="of 1,423 scored entities." />
        <StatTile label="Scorecards with gaps" value="8" detail="have entities at none." tone="danger" />
        <StatTile label="Campaigns on target" value="3 of 5" tone="warning" />
      </div>
    </GuideSection>
    <GuideSection id="usage" title="Usage">
      <DoDont do="Say what the number counts." dont="Show a bare number with a vague label.">
        <template #do><StatTile label="Campaigns on target" value="3 of 5" /></template>
        <template #dont><StatTile label="Health" value="3" /></template>
      </DoDont>
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Prop', 'Type', 'Default', 'Description']" :code="[0, 1, 2]" :rows="[
        ['label', 'string', '—', 'What the number is'],
        ['value', 'string | number', '—', 'Already formatted'],
        ['detail', 'string', '—', 'What was counted and against what'],
        ['tone', 'neutral | success | danger | warning', 'neutral', 'Colors the value only'],
        ['href', 'string', '—', 'Makes the tile a link'],
        ['#visual', 'slot', '—', 'A ring, bar or medal'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
