<script setup lang="ts">
import { TooltipContent, TooltipPositioner, TooltipRoot, TooltipTrigger } from "@ark-ui/vue/tooltip";

/**
 * A short, non-essential hint on hover or focus. Never put the only copy of information in a tooltip:
 * touch readers cannot hover. Built on the Ark UI tooltip (Zag.js).
 */
interface Props {
  /** The hint. */
  text: string;
  /** Preferred side. */
  placement?: "top" | "bottom" | "left" | "right";
  /** Suppress the hint while a control's expanded description is visible. */
  disabled?: boolean;
}
withDefaults(defineProps<Props>(), { placement: "top" });
</script>

<template>
  <!-- Mounted only while open: a grid can hold a tooltip in every summary cell. -->
  <TooltipRoot :disabled="disabled" :open-delay="300" :close-delay="100" :positioning="{ placement }" lazy-mount unmount-on-exit>
    <TooltipTrigger as-child><slot /></TooltipTrigger>
    <Teleport to="body">
      <TooltipPositioner class="seikika-ui sk-tooltip-positioner">
        <TooltipContent class="sk-tooltip">{{ text }}</TooltipContent>
      </TooltipPositioner>
    </Teleport>
  </TooltipRoot>
</template>
