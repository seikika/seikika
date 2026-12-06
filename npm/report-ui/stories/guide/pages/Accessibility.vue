<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
</script>

<template>
  <GuidePage kicker="Overview" title="Accessibility" lede="WCAG 2.2 AA is the floor, checked by machines where it can be: the token check fails on any text color under 4.5:1, and the Storybook probe runs axe-core on every story."
    :sections="[['commitments', 'Commitments'], ['checks', 'How it is checked']]">
    <GuideSection id="commitments" title="Commitments">
      <SpecTable :head="['Area', 'Commitment']" :rows="[
        ['Contrast', 'Every text token is at least 4.5:1 on bg, card and tint, in light and dark. Field borders and the focus ring are at least 3:1. Text on the ink bar is at least 7:1.'],
        ['Color alone', 'A level always has its word (none, bronze, silver, gold) beside the color. Not-assessed adds a hatch pattern, not just a hue.'],
        ['Focus', 'A 2px calibration-blue outline, 2px offset, on every interactive element. Overlays trap focus while open and return it to their trigger.'],
        ['Keyboard', 'Tabs, tree views, cascade selects and grids follow the WAI-ARIA patterns through Ark UI and Zag.js: arrows move, Enter chooses, Escape closes.'],
        ['Targets', 'At least 24 by 24 CSS pixels; 32 to 36 for primary controls.'],
        ['Motion', 'prefers-reduced-motion sets every duration token to 0ms. Nothing animates on its own.'],
        ['Structure', 'One h1 per page, landmarks for the bar, the rail and main, and a live region for filter results.'],
        ['Reading', 'Running text stops at 68 characters, wraps with text-wrap: pretty, and never sits in an all-caps block.'],
      ]" />
    </GuideSection>
    <GuideSection id="checks" title="How it is checked">
      <SpecTable :head="['Check', 'Command']" :code="[1]" :rows="[
        ['Token contrast and brand values', 'pnpm --filter @seikika/design check'],
        ['axe-core and keyboard contracts on every story', 'pnpm --filter @seikika/astro-report probe'],
        ['Report smoke, desktop and 390px', 'pnpm --filter @seikika/astro-report smoke'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
