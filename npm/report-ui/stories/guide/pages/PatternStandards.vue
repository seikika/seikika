<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import DoDont from "../DoDont.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Standards and meta-standards" lede="Standards rate the work; meta-standards rate the standards. They answer different people's questions, so they live in different places, not just behind different badges."
    :sections="[['rail', 'The rail'], ['hierarchy', 'Information hierarchy'], ['surface', 'The meta surface'], ['rules', 'Rules']]">
    <GuideSection id="rail" title="The rail">
      <p>Each group lists the same collections in the same order, so a reader who knows one side knows the other. A collection with nothing in it is not shown, except the standards' Assessments, which explains how to start.</p>
      <SpecTable :head="['Group', 'Entries', 'Address']" :rows="[
        ['Report', 'Overview · Catalog (the work\'s kinds only)', 'overview, catalog'],
        ['Standards', 'Tracks · Campaigns · Scorecards · Rubrics · Assessments', 'tracks, campaigns, …'],
        ['Meta-standards', 'Health · Catalog · Tracks · Campaigns · Scorecards · Rubrics · Assessments', 'meta, then each list with ?role=meta'],
        ['More', 'Actions and Comparison, when the portal has them', 'actions, compare'],
      ]" />
      <p>Labels in the meta group drop the “Meta-” prefix: the group heading and its framed-ladder mark carry the role. Accessible names keep it (“Meta-standard tracks”), because a screen reader hears one tab at a time.</p>
    </GuideSection>
    <GuideSection id="hierarchy" title="Information hierarchy">
      <SpecTable :head="['Place', 'Standards (owners, CTO)', 'Meta-standards (operators)']" :rows="[
        ['Home', 'Overview: the work, then the standards that need attention', 'Health: a verdict, a tile per part of the model, what to fix first'],
        ['Catalog', 'The work\'s kinds: services, repositories, files', 'The meta-catalog: scorecards, rules, kinds, fields, connectors, rubrics, assessments, tracks, campaigns'],
        ['Collections', 'tracks, campaigns, scorecards, rubrics, assessments', 'The same pages with ?role=meta, each linked to the other side'],
        ['Overview', '“Standards that need attention” in the main flow', 'A separate meta-surface panel after the work, top three only, linking to Health'],
        ['Group comparisons', 'Owner, source and kind standings count work entities only', 'Never mixed into comparisons'],
        ['Detail page', 'Standard mark beside the title', 'Meta-standard mark, and gold explained as well-formed'],
      ]" />
      <p>Every entity has one home. A kind with its own list (Track, Campaign, Rubric, Assessment) opens that list from the catalog, and the old <code>catalog/Campaign</code> address redirects there. A track, campaign, rubric or assessment is on the meta side when every scorecard it holds, or the kind it judges, is a meta-standard.</p>
    </GuideSection>
    <GuideSection id="surface" title="The meta surface">
      <p>Anything about the standards themselves sits on <code>.sk-meta-surface</code>: a double line on the tint (<code>--color-meta-bg</code>). Cards, kind tiles, the Health panel and the overview's meta panel all use it, with the framed-ladder mark beside the title. The shape is the cue, not a hue: a meta color would collide with the medals and with judged purple, so <code>--color-meta</code> is the muted ink. Status pills on the surface sit on the card color, so their ink keeps AA contrast.</p>
      <div class="sk-meta-surface" style="padding: 12px 14px; border-radius: 10px; max-width: 360px">
        <strong>Rules are well-formed</strong> <RoleMark role="meta" />
        <div style="font-size: 13px; color: var(--color-muted)">12 of 14 rules at gold</div>
      </div>
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <DoDont do="Give operators their own group, home and lists." dont="Interleave meta-standards in the owner's list and rely on a badge to tell them apart.">
        <template #do><div><strong>Standards</strong><br />Scorecards · 29<br /><strong>Meta-standards</strong><br />Scorecards · 10</div></template>
        <template #dont><div>CI speed <RoleMark role="standard" /><br />Rules are well-formed <RoleMark role="meta" /><br />Skills <RoleMark role="standard" /></div></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
