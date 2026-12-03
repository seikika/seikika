<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
import Button from "@seikika/ui/components/Button.vue";
</script>

<template>
  <GuidePage kicker="Brand" title="Brand in use" lede="The same few moves carry the brand across three surfaces: an ink bar or header, warm paper neutrals, and a single vermilion square that marks where you are."
    :sections="[['moves', 'The brand moves'], ['surfaces', 'Surfaces']]">
    <GuideSection id="moves" title="The brand moves">
      <SpecTable :head="['Move', 'Report and portal', 'Docs (Starlight)', 'Homepage']" :rows="[
        ['Ink bar', 'Brand bar with mark and portal title', 'Header hairline on paper, ink in dark', 'Ink hero band'],
        ['Paper neutrals', 'color.bg, color.card, color.tint', 'Starlight grays mapped to palette.neutral', 'Paper page'],
        ['Checkpoint', 'Current rail item and active explorer tab', 'Current sidebar page; table of contents', 'Mark only'],
        ['Heavy sans headings', 'weight 760, display tracking', 'Same', 'Same'],
        ['Calibration blue', 'Links, focus, selection', 'Starlight accent', 'Primary call to action'],
      ]" />
    </GuideSection>
    <GuideSection id="surfaces" title="Surfaces">
      <Example surface="ink" layout="stack" caption="The report's brand bar. Title and meta in on-ink; the action is a ghost button outlined in on-ink.">
        <div style="display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap">
          <div style="display: flex; align-items: center; gap: 12px">
            <BrandMark :size="28" tone="ink" />
            <div><strong style="font-size: var(--font-size-lg); letter-spacing: var(--font-tracking-wordmark)">Seikika for Seikika</strong><br /><small style="opacity: .75">1,647 entities · 39 scorecards</small></div>
          </div>
          <Button size="sm" style="color: inherit; border-color: color-mix(in srgb, currentColor 45%, transparent); background: transparent">Explore catalog</Button>
        </div>
      </Example>
      <div style="height: var(--space-4)" />
      <Example surface="bg" caption="A rail item marked as current: card fill, hairline, bold label and the 6px checkpoint.">
        <nav class="sk-rail-group" style="width: 240px; margin: 0">
          <span class="sk-rail-heading">Standards</span>
          <a class="sk-rail-item" href="#surfaces">Standards <span class="sk-badge" data-variant="count">29</span></a>
          <a class="sk-rail-item" href="#surfaces" aria-current="page">Meta-standards <span class="sk-badge" data-variant="count">10</span></a>
        </nav>
      </Example>
    </GuideSection>
  </GuidePage>
</template>
