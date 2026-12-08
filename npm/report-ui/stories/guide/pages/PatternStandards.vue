<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import DoDont from "../DoDont.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Standards and meta-standards" lede="Standards rate the work; meta-standards rate the standards. They answer different people's questions, so they live in different places, not just behind different badges."
    :sections="[['rail', 'The rail'], ['hierarchy', 'Information hierarchy'], ['counts', 'Counts and side lists'], ['levels', 'Levels on an entity page'], ['surface', 'The meta surface'], ['rules', 'Rules']]">
    <GuideSection id="rail" title="The rail">
      <p>Each group lists the same collections in the same order, so a reader who knows one side knows the other. A collection with nothing in it is not shown, except the standards' Assessments, which explains how to start.</p>
      <SpecTable :head="['Group', 'Entries', 'Address']" :rows="[
        ['Report', 'Overview · Catalog (the work\'s kinds only)', 'overview, catalog'],
        ['Standards', 'Tracks · Campaigns · Scorecards · Rubrics · Assessments', 'tracks, campaigns, …'],
        ['Meta-standards', 'Health · Catalog · Tracks · Campaigns · Scorecards · Rubrics · Assessments', 'meta, then each list with ?role=meta'],
        ['More', 'Actions and Comparison, when the portal has them', 'actions, compare'],
      ]" />
      <p>The Meta-standards group starts collapsed: most operators run the meta-scoring package as it ships, and owners never need it. It opens by itself on any of its pages, and remembers the reader's choice elsewhere. On the narrow tab row, where headings hide, its tabs always show.</p>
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
    <GuideSection id="counts" title="Counts and side lists">
      <p>An operator who adds three standards beside a meta package of seventeen must see three. Every number and every list says which side it counts.</p>
      <SpecTable :head="['Place', 'Counts']" :rows="[
        ['Top bar and overview tiles', 'The work\'s entities and the standards\' scorecards and checks only'],
        ['Overview meta panel', 'Its own progress line: model parts at the top level, meta checks passing'],
        ['What\'s in the box', 'The work\'s kinds; the model\'s kinds as one link to the meta-catalog'],
        ['A scorecard or rule page\'s side list', 'Only its own side (“Scorecards 3”), then a link to the other side (“17 meta-scorecards →”)'],
        ['Breadcrumb and rail item', 'A standard\'s scorecard sits under Standards › Scorecards, not the meta-catalog'],
      ]" />
      <p>A kind is on the meta side when the core reserves it or its definition says <code>role: meta</code>, as a package's <code>Waiver</code> and <code>Finding</code> do (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-catalog lists every such kind, including actions, users and groups, even before it holds anything, so an operator can discover what the platform offers: the rail lists them under “Not used yet”, and the page names them in one sentence.</p>
      <DoDont do="Count each side apart, and link from each side's list to the other." dont="Report “309 entities · 20 scorecards” when the work has 119 and the standards 3.">
        <template #do><div><strong>119 entities · 3 scorecards</strong><br /><span style="color: var(--color-muted)">Meta-standards: 30 of 189 model parts at the top level</span></div></template>
        <template #dont><div><strong>309 entities · 20 scorecards</strong></div></template>
      </DoDont>
    </GuideSection>
    <GuideSection id="levels" title="Levels on an entity page">
      <p>The page is about the entity: its name, id, kind and owner come first and stay the largest text. Its levels follow as one small chip per scorecard (medal, level word, scorecard title, a check at the top level), so a reader sees every scorecard at once and none is singled out. The checks total sits under the chips in muted text.</p>
      <p>A scorecard's or rule's own page answers “What is it?” from its definition: title, description, why, the kind it rates, owner, track, levels and each level's rules with their fixes. The kind's generic description (“A set of rules that rates entities of one kind”) is a quiet note after it, never the answer.</p>
      <DoDont do="One compact chip per scorecard under the entity's name." dont="A large medal for the lowest level beside the name, and the other scorecards as a run of text.">
        <template #do><div><strong>Seikika</strong><br /><span style="font-size: 13px">● Bronze ✓ Docs with titles · ● Bronze ✓ Docs with working links</span></div></template>
        <template #dont><div><strong>Seikika</strong> <span style="font-size: 28px; color: var(--color-bronze)">Bronze</span><br /><span style="font-size: 13px">Docs with titles: bronze · Docs with working links: bronze</span></div></template>
      </DoDont>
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
