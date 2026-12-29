<script setup lang="ts">
/** Who is signed in, how the portal looks on this device, and the way out. */
import { onMounted, onUnmounted, ref } from "vue";
import { chooseTheme, theme, type Theme } from "../theme";
import SignOutButton from "./SignOutButton.vue";

defineProps<{ name: string; id: string; href?: string }>();
const open = ref(false);
const root = ref<HTMLElement>();
const trigger = ref<HTMLButtonElement>();
const choices: { value: Theme; label: string }[] = [
  { value: "system", label: "Same as device" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" },
];
function outside(event: Event) {
  if (open.value && !root.value?.contains(event.target as Node)) open.value = false;
}
function escape() {
  if (!open.value) return;
  open.value = false;
  trigger.value?.focus();
}
onMounted(() => { document.addEventListener("pointerdown", outside); document.addEventListener("focusin", outside); });
onUnmounted(() => { document.removeEventListener("pointerdown", outside); document.removeEventListener("focusin", outside); });
</script>

<template>
  <div ref="root" class="portal-account" @keydown.esc="escape">
    <button ref="trigger" type="button" class="sk-button" :aria-expanded="open" aria-controls="portal-account-menu" @click="open = !open">
      <span class="sr">Account: </span>{{ name }}
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m3 4.5 3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.6" /></svg>
    </button>
    <div v-show="open" id="portal-account-menu" class="portal-account-menu">
      <p><a v-if="href" :href="href" @click="open = false">{{ name }}</a><strong v-else>{{ name }}</strong><br /><span class="sub">Signed in as {{ id }}</span></p>
      <fieldset>
        <legend>Theme</legend>
        <label v-for="choice in choices" :key="choice.value"><input type="radio" name="portal-theme" :value="choice.value" :checked="theme === choice.value" @change="chooseTheme(choice.value)" /> {{ choice.label }}</label>
      </fieldset>
      <SignOutButton />
    </div>
  </div>
</template>
