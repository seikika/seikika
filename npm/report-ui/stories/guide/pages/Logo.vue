<script setup lang="ts">
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import DoDont from "../DoDont.vue";
import SpecTable from "../SpecTable.vue";
import BrandMark from "@seikika/ui/components/BrandMark.vue";
</script>

<template>
  <GuidePage kicker="Brand" title="Logo and mark" lede="The calibration mark is three bands of a gauge, the middle one short of full, with a vermilion checkpoint where it should reach. It says what Seikika does: measure work against a standard and show the gap."
    :sections="[['mark', 'The mark'], ['tones', 'Tones'], ['lockup', 'Lockup'], ['space', 'Clear space and size'], ['misuse', 'Misuse'], ['files', 'Files and tokens']]">
    <GuideSection id="mark" title="The mark" intro="Drawn on a 40-unit grid: bands 7 units tall with 4-unit gaps; the checkpoint is a 7-unit square that completes the middle band's row.">
      <Example surface="bg" caption="BrandMark at 96px. The bands are ink; the checkpoint is color.brand.">
        <BrandMark :size="96" label="Seikika" />
        <dl class="sg-anatomy">
          <dt>Bands</dt><dd>Three readings. The short middle band is the work as it stands.</dd>
          <dt>Checkpoint</dt><dd>Where the standard says it should be. The only vermilion in the mark.</dd>
          <dt>Grid</dt><dd>40 units; 4-unit margin; nothing rounded.</dd>
        </dl>
      </Example>
    </GuideSection>
    <GuideSection id="tones" title="Tones" intro="Three tones cover every surface. Pick by the surface, never by taste.">
      <div class="sg-grid">
        <Example surface="bg" caption="paper: on paper, card and white." code='<BrandMark tone="paper" />'><BrandMark :size="56" tone="paper" /></Example>
        <Example surface="ink" caption="ink: on the ink brand bar and dark hero panels." code='<BrandMark tone="ink" />'><BrandMark :size="56" tone="ink" /></Example>
        <Example surface="card" caption="mono: one-color print, favicons at 16px, embossing." code='<BrandMark tone="mono" />'><BrandMark :size="56" tone="mono" /></Example>
      </div>
    </GuideSection>
    <GuideSection id="lockup" title="Lockup" intro="Mark plus the wordmark &quot;Seikika&quot; set in the body sans at weight 760 with -0.02em tracking. The docs header and the homepage use the lockup files; the report bar sets the wordmark as live text so it can be the portal's own title.">
      <div class="sg-grid" style="--sg-min: 320px">
        <Example surface="bg" caption="lockup.svg on paper"><img :src="'./brand/lockup.svg'" alt="Seikika" height="40" /></Example>
        <Example surface="ink" caption="lockup-on-ink.svg on ink"><img :src="'./brand/lockup-on-ink.svg'" alt="Seikika" height="40" /></Example>
      </div>
    </GuideSection>
    <GuideSection id="space" title="Clear space and size">
      <SpecTable :head="['Rule', 'Value']" :rows="[
        ['Clear space on every side', 'One band height (7/40 of the mark)'],
        ['Minimum size, screen', '16px (use tone=mono below 20px)'],
        ['Brand bar', '28px mark, 18px wordmark (font.size.lg)'],
        ['Docs header', '32px lockup height'],
        ['Favicon', 'mark-mono.svg'],
      ]" />
      <Example surface="bg" caption="16, 20, 28, 37 and 64 pixels" style="margin-top: var(--space-4)">
        <BrandMark :size="16" tone="mono" /><BrandMark :size="20" /><BrandMark :size="28" /><BrandMark :size="37" /><BrandMark :size="64" />
      </Example>
    </GuideSection>
    <GuideSection id="misuse" title="Misuse">
      <DoDont do="Use the ink tone on dark surfaces; the checkpoint lightens so it still reads." dont="Put the paper mark on ink: the bands disappear.">
        <template #do><div style="background: var(--color-ink); padding: 16px; border-radius: 8px"><BrandMark :size="48" tone="ink" /></div></template>
        <template #dont><div style="background: var(--color-ink); padding: 16px; border-radius: 8px"><BrandMark :size="48" tone="paper" /></div></template>
      </DoDont>
      <div style="height: var(--space-4)" />
      <DoDont do="Keep the checkpoint vermilion and square." dont="Recolor the checkpoint to a status color or round it: it stops being the brand and starts looking like a pass or fail.">
        <template #do><BrandMark :size="48" /></template>
        <template #dont><span style="--color-brand: var(--color-success)"><BrandMark :size="48" /></span></template>
      </DoDont>
    </GuideSection>
    <GuideSection id="files" title="Files and tokens">
      <SpecTable :head="['Asset', 'Path or token']" :code="[1]" :rows="[
        ['Mark on paper', 'npm/site/public/brand/mark.svg'],
        ['Mark on ink', 'npm/site/public/brand/mark-on-ink.svg'],
        ['One color', 'npm/site/public/brand/mark-mono.svg'],
        ['Lockups', 'lockup.svg, lockup-on-ink.svg'],
        ['Inline component', '@seikika/ui/components/BrandMark.vue'],
        ['Rebrand hook', '--brand-mark, --brand-mark-on-ink, --brand-wordmark'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
