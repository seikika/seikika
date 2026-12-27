import type { StorybookConfig } from "@storybook/vue3-vite";
import vue from "@vitejs/plugin-vue";
import { mergeConfig } from "vite";

export default {
  framework: { name: "@storybook/vue3-vite", options: { docgen: false } },
  stories: ["../stories/**/*.stories.ts"],
  staticDirs: ["../../site/public"],
  // The first story is what the address without a path opens, so the review map comes first.
  storySorts: [{ order: ["Start here", "Hosted portal", "Pages", "States", "Design system", ["Overview", ["Introduction", "Personas"], "Brand", "Foundations", "Components", "Patterns"], "Documentation"] }],
  core: { disableTelemetry: true },
  viteFinal: config => mergeConfig(config, { plugins: [vue()], resolve: { dedupe: ["vue"] } }),
} satisfies StorybookConfig;
