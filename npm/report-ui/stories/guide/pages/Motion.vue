<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import SpecTable from "../SpecTable.vue";
import Button from "@seikika/ui/components/Button.vue";
import { tokens } from "../tokens";

const motion = tokens("motion");
const moved = ref(false);
</script>

<template>
  <GuidePage kicker="Foundations" title="Motion" lede="Motion explains where something came from and nothing else. Sheets slide 24px from their edge, popovers fade, and nothing loops. Reduced motion sets every duration to 0ms."
    :sections="[['tokens', 'Tokens'], ['try', 'Try it'], ['rules', 'Rules']]">
    <GuideSection id="tokens" title="Tokens">
      <SpecTable :head="['Token', 'Value', 'Use']" :code="[0, 1]" :rows="motion.map(t => [t.css, t.value, t.description])" />
    </GuideSection>
    <GuideSection id="try" title="Try it">
      <div style="display: grid; gap: var(--space-3)">
        <Button variant="primary" @click="moved = !moved">Move the samples</Button>
        <div v-for="d in ['fast', 'base', 'slow']" :key="d" style="display: grid; grid-template-columns: 200px 1fr; align-items: center; gap: 12px">
          <code>--motion-duration-{{ d }}</code>
          <div style="height: 28px; background: var(--color-tint); border-radius: 4px; position: relative">
            <span :style="{ position: 'absolute', insetBlock: '4px', insetInlineStart: '4px', width: '20px', background: 'var(--color-accent)', borderRadius: '2px', transform: moved ? 'translateX(calc(min(60vw, 600px)))' : 'none', transition: `transform var(--motion-duration-${d}) var(--motion-easing-standard)` }" />
          </div>
        </div>
      </div>
    </GuideSection>
    <GuideSection id="rules" title="Rules">
      <ul>
        <li>Enter with <code>--motion-easing-standard</code>, leave with <code>--motion-easing-exit</code> and a shorter duration.</li>
        <li>Animate opacity and transform only. Never animate layout, color of text, or a score.</li>
        <li>No motion on load; nothing moves unless the reader did something.</li>
      </ul>
    </GuideSection>
  </GuidePage>
</template>
