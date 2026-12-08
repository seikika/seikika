<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import DoDont from "../DoDont.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Collections" lede="Every list of things (kinds, tracks, campaigns, scorecards, rubrics) is one CollectionView: a search, its filters, a count, and a switch between cards and a grid. Cards are for scanning; the grid is for sorting and grouping."
    :sections="[['anatomy', 'Anatomy'], ['addresses', 'Addresses'], ['live', 'See it live'], ['rules', 'Rules']]">
    <GuideSection id="anatomy" title="Anatomy">
      <SpecTable :head="['Part', 'Component', 'Behaviour']" :rows="[
        ['Search', 'CollectionView', 'Filters cards and grid alike; the count says how many of how many are shown'],
        ['Filters', 'the filters slot', 'Side, standing or basis selects that belong to that list'],
        ['View switch', 'ViewSwitch (.sk-segmented)', 'Cards or grid, as pressed buttons with icons; remembered per list in localStorage'],
        ['Cards', 'the cards slot', 'The list\'s own cards: TrackCard, CampaignCard, kind tiles'],
        ['Grid', 'DataGrid', 'Sortable columns, grouping where a column allows it, one row per item'],
        ['Group row', 'DataGrid', 'A large chevron and the row count; collapsed, each column summarizes its rows (a sum or average, a value distribution, or distinct and empty counts)'],
        ['Column settings', 'GridColumnMenu', 'Pin, group and reorder in an overlay anchored to its button at the right of the toolbar; Escape or a click outside closes it'],
        ['Empty', 'the empty slot', 'Says why nothing is shown and how to change that'],
      ]" />
    </GuideSection>
    <GuideSection id="addresses" title="Addresses">
      <p>Each list has one address and each item one detail page. <code>?view=grid</code> opens a list as a grid and is written back when the reader switches; <code>?q=</code> carries the search; <code>?role=meta</code> picks the meta-standards' side. On hosts that serve it, such as seikika.com, the same routes are paths (<code>/report/tracks?view=grid</code>) instead of hashes.</p>
    </GuideSection>
    <GuideSection id="live" title="See it live">
      <SpecTable :head="['Story', 'Shows']" :rows="[
        ['Pages / Seikika for Seikika / Tracks grid', 'The tracks list as a grid'],
        ['Pages / Seikika for Seikika / Campaigns grid', 'One campaigns page with a standing filter'],
        ['Pages / Seikika for Seikika / Catalog grid', 'The catalog\'s kinds as a grid'],
        ['Pages / Seikika for Seikika / Meta kinds', 'The meta-catalog as cards on the meta surface'],
        ['Pages / Seikika for Seikika / Meta health', 'The meta-standards\' home'],
      ]" />
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <DoDont do="Summarize a collapsed group in every column: avg 12.3, a small distribution of an enum with its counts on hover, or “42 distinct · 3 empty”." dont="Collapse a group to a label and a row of empty cells.">
        <template #do><div><strong>▸ team-a · 14</strong> &nbsp; avg 3.2 &nbsp; ▆▃▁ gold 9 · silver 4 · none 1</div></template>
        <template #dont><div>▸ team-a (14)</div></template>
      </DoDont>
      <DoDont do="Lay a short list of cards out in a grid aligned to the top; keep masonry columns for long lists." dont="Let column balancing push one of two cards down the page.">
        <template #do><div>▭ ▭ — both cards start on one line</div></template>
        <template #dont><div>▭<br />&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;▭</div></template>
      </DoDont>
      <DoDont do="Fold kinds with no entities into one sentence after the list, and put unscored kinds after the rated ones, quieter." dont="Give an empty kind a full card with a zero on it.">
        <template #do><div><strong>Services</strong> · 12 entities<br /><span style="color: var(--color-muted)">3 kinds have no entities in this snapshot: Topic, API, Domain.</span></div></template>
        <template #dont><div><strong>Topic</strong> · 0 entities<br /><strong>API</strong> · 0 entities</div></template>
      </DoDont>
    </GuideSection>
  </GuidePage>
</template>
