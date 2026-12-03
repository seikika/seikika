<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import DoDont from "../DoDont.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Standards and meta-standards" lede="Standards rate the work; meta-standards rate the standards. They answer different people's questions, so they live in different places, not just behind different badges."
    :sections="[['hierarchy', 'Information hierarchy'], ['marks', 'Marks'], ['rules', 'Rules']]">
    <GuideSection id="hierarchy" title="Information hierarchy">
      <SpecTable :head="['Place', 'Standards (owners, CTO)', 'Meta-standards (operators)']" :rows="[
        ['Rail', 'Standards entry, first in the group', 'Meta-standards entry, second, with its own count'],
        ['Index page', 'scorecards: an introduction for owners, then the tracks', 'scorecards?role=meta: an introduction for operators, linked back'],
        ['Overview', '“Standards that need attention” in the main flow', 'A separate, dashed Meta-standards panel after the work, top three only'],
        ['Group comparisons', 'Owner, source and kind standings count work entities only', 'Never mixed into comparisons'],
        ['Scorecard page', 'Standard mark beside the title', 'Meta-standard mark, and gold explained as well-formed'],
      ]" />
    </GuideSection>
    <GuideSection id="marks" title="Marks">
      <p style="display: flex; gap: 12px"><RoleMark role="standard" /><RoleMark role="meta" /></p>
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <DoDont do="Give operators their own index and panel." dont="Interleave meta-standards in the owner's list and rely on a badge to tell them apart.">
        <template #do><div><strong>Standards</strong> · 29<br /><strong>Meta-standards</strong> · 10</div></template>
        <template #dont><div>CI speed <RoleMark role="standard" /><br />Rules are well-formed <RoleMark role="meta" /><br />Skills <RoleMark role="standard" /></div></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
