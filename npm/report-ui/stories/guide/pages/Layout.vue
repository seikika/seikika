<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import Example from "../Example.vue";
import { tokens } from "../tokens";

const space = tokens("space");
const layout = [...tokens("layout"), ...tokens("z")];
</script>

<template>
  <GuidePage kicker="Foundations" title="Spacing and layout" lede="A 4-pixel base and a desktop-first shell: an ink bar, a navigation rail beside the page from 1100px, and content that uses the width for data and the measure for prose."
    :sections="[['space', 'Spacing scale'], ['shell', 'The shell'], ['breakpoints', 'Breakpoints'], ['tokens', 'Layout tokens']]">
    <GuideSection id="space" title="Spacing scale" intro="Ten steps. Use 1 to 3 inside components, 4 to 6 between components, 7 and up between page sections.">
      <div v-for="t in space" :key="t.path" class="sg-scale-row">
        <code>{{ t.css }}</code><code>{{ t.value }}</code><div class="sg-bar" :style="{ width: t.value }" />
      </div>
    </GuideSection>
    <GuideSection id="shell" title="The shell" intro="AppShell from @seikika/ui. The bar is 56px of ink. The rail is 264px and sticky. The page is capped at 1440px.">
      <Example surface="bg" layout="stack" caption="Anatomy at desktop width.">
        <div style="display: grid; grid-template-rows: 28px 1fr; height: 200px; border: 1px solid var(--color-line); border-radius: 8px; overflow: hidden; font-size: 12px">
          <div style="background: var(--color-ink); color: var(--color-on-ink); display: flex; align-items: center; padding: 0 10px">Bar · layout.header</div>
          <div style="display: grid; grid-template-columns: 30% 1fr">
            <div style="border-inline-end: 1px solid var(--color-line); padding: 8px">Rail · layout.sidebar<br />views, then scope</div>
            <div style="padding: 8px; display: grid; gap: 6px; align-content: start">
              <div style="background: var(--color-card); border: 1px solid var(--color-line); border-radius: 6px; padding: 6px">Section card · prose capped at measure.prose</div>
              <div style="background: var(--color-card); border: 1px solid var(--color-line); border-radius: 6px; padding: 6px">Table · full width</div>
            </div>
          </div>
        </div>
      </Example>
    </GuideSection>
    <GuideSection id="breakpoints" title="Breakpoints">
      <SpecTable :head="['Width', 'Shell', 'Rail', 'Secondary panels']" :rows="[
        ['1100px and up', 'Bar, rail beside page', 'Vertical, sticky, scope tree inline', 'Side sheet from the end, 1040px wide'],
        ['600 to 1099px', 'Bar, rail above page', 'Horizontal scrolling row', 'Scope in a start sheet; explorer full width'],
        ['Under 600px', 'Bar wraps; actions below title', 'Horizontal scrolling row', 'Sheets take the full screen'],
      ]" />
    </GuideSection>
    <GuideSection id="tokens" title="Layout tokens">
      <SpecTable :head="['Token', 'Value', 'Use']" :code="[0, 1]" :rows="layout.map(t => [t.css, t.value, t.description])" />
    </GuideSection>
  </GuidePage>
</template>
