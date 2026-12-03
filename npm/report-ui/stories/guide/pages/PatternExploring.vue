<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
</script>

<template>
  <GuidePage kicker="Patterns" title="Exploring a federation" lede="Scope says where you are; the explorer says what you are looking at. Scope lives in the rail as a tree. The explorer opens in a side sheet over the page, so reading is never pushed down by tools."
    :sections="[['flow', 'The flow'], ['live', 'See it live']]">
    <GuideSection id="flow" title="The flow">
      <ol>
        <li>Pick a scope in the rail's tree. Counts show how many entities each branch holds; an unavailable source says so.</li>
        <li>Read the page for that scope: the overview, a standard, a kind.</li>
        <li>Press <strong>Explore</strong> in the bar. The sheet opens on the source map, the entity browser or the relationships.</li>
        <li>Filter with the cascade, group by any property, and open an entity. The sheet closes and the page navigates.</li>
        <li>“Explore this page's N entities” opens the same sheet limited to what the page lists.</li>
      </ol>
    </GuideSection>
    <GuideSection id="live" title="See it live">
      <SpecTable :head="['Story', 'Shows']" :rows="[
        ['Pages / Relationships / Team ownership', 'The scope tree on a three-level federation'],
        ['Pages / Seikika for Seikika / Explorer open', 'The explorer sheet over a catalog kind page'],
        ['Pages / Seikika for Seikika / Meta standards', 'The operators\' index'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
