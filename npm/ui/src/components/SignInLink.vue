<script setup lang="ts">
import { computed } from "vue";
import type { ApiResult } from "../api";

const props = defineProps<{ result?: ApiResult | null }>();

// Behind a proxy, /report is the page that asks for sign-in. With browser sign-in the 401 names
// the route, which can bring the reader back here. The hash changes without a render, so the
// address is worked out when the link is used.
function comeBack(event: Event) {
  const signIn = props.result?.body?.sign_in;
  if (typeof signIn !== "string") return;
  const here = location.pathname + location.search + location.hash;
  (event.currentTarget as HTMLAnchorElement).href = signIn + "?" + new URLSearchParams({ return_to: here });
}
/** The server says so when no browser can sign in. A link would only lead back to this page. */
const tokensOnly = computed(() => props.result?.body?.sign_in === null);
</script>

<template>
  <span v-if="tokensOnly">Access tokens only</span>
  <a v-else :href="result?.body?.sign_in ?? '/report'" @pointerdown="comeBack" @click="comeBack"><slot>Sign in</slot></a>
</template>
