<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
import Callout from "@seikika/ui/components/Callout.vue";
</script>

<template>
  <GuidePage kicker="Seikika design system" title="Calibration" lede="The design language of the Seikika portal, the published report and the docs. It is built for people who read evidence for a living: calm surfaces, one checkpoint of color, dense tables that stay legible, and text that never runs the width of a desktop screen."
    :sections="[['principles', 'Principles'], ['layers', 'How it is built'], ['contents', 'What is in this guide'], ['adding', 'Adding a component']]">
    <GuideSection id="principles" title="Principles" intro="Every decision in this guide traces to one of these. When two conflict, the earlier one wins.">
      <div class="sg-grid" style="--sg-min: 300px">
        <div class="sg-persona"><h3>1. Evidence before decoration</h3><p>A medal, a bar or a color always means a measured or judged fact. Nothing is colored for mood. If a reader asks "why is this red?", the page can answer.</p></div>
        <div class="sg-persona"><h3>2. One checkpoint</h3><p>Vermilion marks where you are and the brand itself, never a status. Calibration blue is the only interactive color. Everything else is paper and ink.</p></div>
        <div class="sg-persona"><h3>3. Read, then act</h3><p>Prose stops at 68 characters. Tables, grids and charts take the full width because they are scanned, not read. Each page leads with its conclusion.</p></div>
        <div class="sg-persona"><h3>4. Desktop first, never desktop only</h3><p>The rail, wide tables and side sheets are built for a developer's monitor. Below 1100px the same content stacks; below 600px it still works on a phone.</p></div>
        <div class="sg-persona"><h3>5. Keyboard, contrast and motion are defaults</h3><p>Every text token meets WCAG AA in light and dark. Every overlay traps focus and returns it. Reduced motion zeroes every duration.</p></div>
        <div class="sg-persona"><h3>6. Works without a server</h3><p>The report is a single offline file. Components inline their art (the mark is SVG, not a URL) and depend on no fonts or CDNs.</p></div>
      </div>
    </GuideSection>

    <GuideSection id="layers" title="How it is built" intro="Four layers. Each one depends only on the layers above it in this table.">
      <SpecTable :head="['Layer', 'Package', 'What lives there', 'Replaceable by']" :code="[1]" :rows="[
        ['Tokens', '@seikika/design', 'DTCG 2025.10 JSON for color, type, space, radius, shadow, motion, layout and z-order, with a resolver for dark and reduced motion. build-tokens.mjs renders them into tokens.css.', 'Any DTCG tool (Style Dictionary, Terrazzo)'],
        ['Primitives', '@ark-ui/vue 5.40', 'Headless behavior: dialog, tree view, tooltip, and the Zag.js machines under the cascade select. Ark ships the same API for React, Solid and Svelte, so extension bundles in another framework get the same behavior.', 'Reka UI or raw Zag.js machines'],
        ['Kit', '@seikika/ui', 'The skin (components.css) and Vue components: Button, Badge, Callout, StatTile, EmptyState, SideSheet, ScopeTree, Tooltip, AppShell, BrandMark, DataGrid (TanStack), CascadeSelect, LevelBadge, RoleMark, page frames.', 'Kept: this is the brand'],
        ['Apps', 'report-ui, ui, site', 'Pages and domain views: the report, the hosted portal, the docs theme.', 'n/a'],
      ]" />
      <Callout tone="info" title="Why our own kit on Ark, not an off-the-shelf library" style="margin-top: var(--space-4)">
        PrimeVue moved to a commercial licence, Vuetify and Material impose their own visual language, and Tailwind kits fight the offline single-file report. Ark gives us accessible behavior under an MIT licence on the same Zag.js version we already pin, and leaves every pixel to our tokens. See docs/design/design-system.md for the full gap analysis.
      </Callout>
    </GuideSection>

    <GuideSection id="contents" title="What is in this guide">
      <SpecTable :head="['Section', 'Pages']" :rows="[
        ['Overview', 'This page · Personas · Voice and content · Accessibility'],
        ['Brand', 'Logo and mark · Brand in use'],
        ['Foundations', 'Color · Typography · Spacing and layout · Shape and elevation · Motion · Iconography · Data visualization'],
        ['Components', 'Actions · Badges and marks · Feedback · Stat tiles · Overlays · Navigation · Fields · Cascade select · Data grid · Scores and progress'],
        ['Patterns', 'Standards and meta-standards · Collections · Filtering · Empty, loading and error · Exploring a federation'],
      ]" />
    </GuideSection>

    <GuideSection id="adding" title="Adding a component" intro="The order matters: a new visual decision starts as a token, never as a hex in a component.">
      <ol>
        <li>If the decision is a new color, size or duration, add it to <code>npm/design/tokens/seikika.tokens.json</code> (and the dark file for colors), then run <code>node npm/design/scripts/build-tokens.mjs</code>.</li>
        <li>If the component has behavior (focus, keyboard, open and close), build it on the matching Ark UI part. Do not hand-roll a dialog, menu, listbox or tree.</li>
        <li>Style it in <code>npm/ui-kit/src/components.css</code> with <code>.sk-</code> classes and <code>data-</code> attributes for variants. Use tokens only; <code>pnpm --filter @seikika/design check</code> fails on a hex.</li>
        <li>Add a page to this guide: what it is for, its variants, a do and a don't, and its props.</li>
      </ol>
      <p style="display: flex; align-items: center; gap: var(--space-2)"><BrandMark :size="20" /> <span>Seikika · Calibration design system</span></p>
    </GuideSection>
  </GuidePage>
</template>
