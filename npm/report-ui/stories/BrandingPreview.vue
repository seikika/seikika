<script setup lang="ts">
import { computed, onBeforeUnmount, provide, reactive, ref, watch } from "vue";
import PortalApp from "../../ui/src/components/PortalApp.vue";
import type { PortalApi } from "../../ui/src/api";
import { portalApi } from "../../ui/src/requests";
import ReportApp from "../src/ReportApp.vue";
import { readBranding, type Branding } from "../src/lib/branding";
import { currentRoute } from "../src/lib/nav";
import { fixture } from "./report";
import starter from "../fixtures/starter.json";
import "../../ui/src/app.css";

const props = defineProps<{ name: string; color: string; logo: string }>();
const branding = reactive<Branding>({ color: props.color, logo: props.logo });
const data = { ...fixture(starter), portal: `${props.name} engineering standards`, branding };
const request: PortalApi = async (path) => {
  const snapshot = String(data.snapshot);
  if (path.startsWith("/v1/views/report")) return { status: 200, body: { ...data, viewer: "alex" }, snapshot };
  if (path === "/v1/views/home") return { status: 200, body: { teams: [], owned: [] }, snapshot };
  if (path === "/v1/snapshot") return { status: 200, body: { snapshot }, snapshot };
  return { status: 204, body: null, snapshot };
};
provide(portalApi, request);

const surface = ref<"portal" | "report">("portal");
const route = ref("overview");
watch(surface, () => {
  const current = currentRoute().slice(1);
  route.value = /^(search|operations|standard-decisions|github-actions)([/?]|$)/.test(current) ? "overview" : current;
}, { flush: "sync" });
const scheme = ref<"light" | "dark">(matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
const colorInput = ref(props.color);
const logoName = ref("");
const showSampleLogo = ref(true);
const logoError = ref("");
const filePicker = ref<HTMLInputElement>();
let logoRequest = 0;
const validColor = computed(() => Boolean(readBranding({ color: colorInput.value }).color));

function editColor(value: string) {
  colorInput.value = value.trim();
  if (validColor.value) branding.color = colorInput.value.toUpperCase();
}

function clearLogo() {
  logoRequest++;
  branding.logo = undefined;
  logoName.value = "";
  showSampleLogo.value = false;
  logoError.value = "";
}

async function selectLogo(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  const request = ++logoRequest;
  if (!/^image\/(png|webp)$/.test(file.type)) {
    logoError.value = "Choose a PNG or WebP image.";
    return;
  }
  if (file.size > 256 * 1024) {
    logoError.value = "Choose a logo no larger than 256 KiB.";
    return;
  }
  const candidate = await readFile(file);
  if (request !== logoRequest) return;
  if (!candidate) {
    logoError.value = "This file could not be read. Choose a different file.";
    return;
  }
  const image = new Image();
  image.src = candidate;
  const decoded = await image.decode().then(() => true, () => false);
  if (request !== logoRequest) return;
  if (!decoded) {
    logoError.value = "This image could not be displayed. Choose a different file.";
    return;
  }
  if (Math.max(image.naturalWidth, image.naturalHeight) > 2048) {
    logoError.value = "Choose a logo at most 2048 pixels in either dimension.";
    return;
  }
  clearLogo();
  branding.logo = candidate;
  logoName.value = file.name;
}

function readFile(file: File) {
  return new Promise<string | undefined>(resolve => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === "string" ? reader.result : undefined);
    reader.onerror = () => resolve(undefined);
    reader.readAsDataURL(file);
  });
}

function reset() {
  clearLogo();
  branding.logo = props.logo;
  showSampleLogo.value = true;
  editColor(props.color);
}
onBeforeUnmount(() => { logoRequest++; });
</script>

<template>
  <div class="branding-board seikika-ui" :data-theme="scheme">
    <section class="branding-settings" aria-labelledby="branding-heading">
      <div class="branding-intro">
        <p>{{ name }} example</p>
        <h2 id="branding-heading">Branding preview</h2>
        <p>One logo and one color for the portal and its report.</p>
      </div>
      <div class="branding-fields">
        <div class="branding-field">
          <p class="branding-field-name">Logo</p>
          <input id="branding-logo" ref="filePicker" type="file" accept="image/png,image/webp" hidden @change="selectLogo" />
          <button class="sk-button" type="button" aria-describedby="branding-logo-hint" @click="filePicker?.click()">Choose logo</button>
          <p id="branding-logo-hint">{{ logoName || (showSampleLogo ? `${name} sample wordmark` : "Seikika default mark") }} · PNG or WebP for a light background</p>
          <button v-if="branding.logo" class="branding-link" type="button" @click="clearLogo">Use Seikika logo</button>
          <p v-if="logoError" class="branding-error" role="alert">{{ logoError }}</p>
        </div>
        <div class="branding-field">
          <label for="branding-hex">Brand color</label>
          <div class="branding-color-input">
            <input type="color" :value="branding.color" aria-label="Choose brand color" @input="editColor(($event.target as HTMLInputElement).value)" />
            <input id="branding-hex" type="text" autocomplete="off" spellcheck="false" :value="colorInput"
              :aria-invalid="!validColor" aria-describedby="branding-color-hint" @input="editColor(($event.target as HTMLInputElement).value)" />
          </div>
          <p id="branding-color-hint" :class="{ 'branding-error': !validColor }">
            {{ validColor ? "Adjusted where needed for contrast." : "Enter a six-digit hex color, such as #635BFF." }}
          </p>
        </div>
        <button class="sk-button branding-reset" type="button" @click="reset">Reset logo and color</button>
      </div>
    </section>

    <section class="branding-preview" aria-labelledby="branding-preview-label">
      <div class="branding-toolbar">
        <h2 id="branding-preview-label">Preview</h2>
        <fieldset class="branding-switch">
          <legend>Surface</legend>
          <label><input v-model="surface" type="radio" name="branding-surface" value="portal" /> Hosted portal</label>
          <label><input v-model="surface" type="radio" name="branding-surface" value="report" /> Standalone report</label>
        </fieldset>
        <fieldset class="branding-switch">
          <legend>Appearance</legend>
          <label><input v-model="scheme" type="radio" name="branding-scheme" value="light" /> Light</label>
          <label><input v-model="scheme" type="radio" name="branding-scheme" value="dark" /> Dark</label>
        </fieldset>
      </div>
      <div class="branding-canvas">
        <component :is="surface === 'portal' ? PortalApp : ReportApp" :key="surface"
          v-bind="surface === 'report' ? { data } : {}" :initial-route="route" :data-theme="scheme" />
      </div>
    </section>
  </div>
</template>

<style>
.branding-board { min-block-size: 100vh; }
.branding-settings, .branding-toolbar { max-inline-size: var(--layout-container); margin-inline: auto; padding-inline: var(--space-5); }
.branding-settings { display: grid; grid-template-columns: minmax(14rem, 1fr) 2fr; gap: var(--space-5); padding-block: var(--space-5); }
.branding-intro h2 { margin: .15rem 0 .2rem; }
.branding-intro p { margin: 0; color: var(--muted); }
.branding-intro p:first-child { font-size: var(--font-size-sm); font-weight: 650; }
.branding-fields { display: flex; flex-wrap: wrap; gap: var(--space-3) var(--space-5); align-items: flex-start; }
.branding-field { min-inline-size: 0; max-inline-size: 100%; flex: 1 1 12rem; }
.branding-field > label, .branding-field .branding-field-name { display: block; color: var(--fg); font-size: inherit; font-weight: 650; margin: 0 0 var(--space-1); }
.branding-field p { color: var(--muted); margin: var(--space-1) 0 0; font-size: var(--font-size-sm); overflow-wrap: anywhere; }
.branding-field .branding-error { color: var(--fail); }
.branding-color-input { display: flex; align-items: center; gap: var(--space-2); }
.branding-color-input input[type="color"] { inline-size: 2.25rem; block-size: 2rem; padding: .15rem; background: var(--card); border: 1px solid var(--line-strong); border-radius: var(--radius-sm); cursor: pointer; }
.branding-color-input input[type="text"] { inline-size: 7.5rem; font-family: var(--font-family-code); }
.branding-link { padding: 0; border: 0; background: none; color: var(--accent); font: inherit; font-size: var(--font-size-sm); text-decoration: underline; text-underline-offset: .15em; cursor: pointer; min-block-size: 24px; }
.branding-reset { margin-block-start: 1.55rem; }
.branding-preview { border-block-start: 1px solid var(--line); }
.branding-toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2) var(--space-5); padding-block: var(--space-2); }
.branding-toolbar h2 { font-size: var(--font-size-md); margin: 0 auto 0 0; }
.branding-switch { display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-3); align-items: center; border: 0; margin: 0; padding: 0; }
.branding-switch legend { float: left; padding: 0; margin-inline-end: var(--space-2); font-size: var(--font-size-sm); font-weight: 650; }
.branding-switch label { display: flex; gap: .15rem; min-block-size: 24px; align-items: center; font-size: var(--font-size-sm); cursor: pointer; }
@media (max-width: 760px) {
  .branding-settings { grid-template-columns: minmax(0, 1fr); gap: var(--space-3); }
  .branding-settings, .branding-toolbar { padding-inline: var(--space-3); }
  .branding-reset { margin-block-start: 0; }
}
@media print {
  .branding-settings, .branding-toolbar { display: none; }
  .branding-preview { border: 0; }
}
</style>
