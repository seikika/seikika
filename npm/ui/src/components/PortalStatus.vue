<script setup lang="ts">
import type { ApiResult } from "../api";
import { computed, onUnmounted, ref, watch } from "vue";
import { holdFocus } from "../focus";
import SignInLink from "./SignInLink.vue";

const props = defineProps<{ result: ApiResult | null; loading: string; missing?: string; /** What the reader continues at once a second try answers. */ next?: () => HTMLElement | undefined }>();
const emit = defineEmits<{ retry: [] }>();
const again = ref<HTMLElement>();
let giveBack: ReturnType<typeof holdFocus> | undefined;
function retry() {
  giveBack = holdFocus();
  emit("retry");
}
// The button goes away with the problem. Somebody using the keyboard continues at what replaced it, not at the top of the page.
onUnmounted(() => giveBack?.(props.next));
// It comes back when the retry fails too.
watch(() => props.result, (result) => { if (result) void giveBack?.(() => again.value); });
/** The server's own refusal names a permission. A refusal with a title of its own says it better. */
const refused = computed(() => props.result?.status === 403 && props.result.body?.title === "forbidden");
/** No browser can sign in to this portal, so a link would only lead back here. */
const tokensOnly = computed(() => props.result?.status === 401 && props.result.body?.sign_in === null);
/** A portal that has just started has nothing to show yet, which is no failure. Who asks here asks again by itself. */
const starting = computed(() => props.result?.status === 503 && props.result.body?.title === "starting");
</script>

<template>
  <p v-if="starting" class="sub" role="status" aria-busy="true">The portal is starting. This fills in by itself. <progress aria-label="Starting" /></p>
  <p v-else-if="!result" class="sub" role="status" aria-busy="true">{{ loading }} <progress :aria-label="loading" /></p>
  <div v-else class="portal-problem" :data-status="result.status" role="alert">
    <strong v-if="result.status === 401">{{ tokensOnly ? "This portal cannot be opened in a browser yet" : "Sign in to continue" }}</strong>
    <strong v-else-if="missing && result.status === 404">{{ missing }}</strong>
    <strong v-else-if="refused">You cannot open this page</strong>
    <strong v-else-if="result.status === 429">Too many requests</strong>
    <strong v-else>{{ result.body?.title ?? (result.status === 0 ? "Unable to connect" : "HTTP " + result.status) }}</strong>
    <p v-if="result.status === 429">Wait a few seconds, then try again.</p>
    <p v-else-if="result.body?.detail && result.status !== 401 && !refused && !(missing && result.status === 404)">{{ result.body.detail }}</p>
    <p v-if="result.status === 403">Your account does not have access to this view. Contact your portal operator if you need access.</p>
    <p v-if="tokensOnly">It accepts access tokens only, which the command line and other programs send. Whoever runs the portal can <a href="https://seikika.com/operators/browser-sign-in/">set up browser sign-in</a>.</p>
    <template v-else-if="result.status === 401">
      <p><SignInLink class="portal-sign-in" :result="result" /></p>
      <p>If you cannot sign in, contact your portal operator.</p>
    </template>
    <p v-if="result.status === 503">The service is temporarily unavailable. Please try again shortly.</p>
    <button v-if="result.status !== 401 && result.status !== 403 && !(missing && result.status === 404)" ref="again" type="button" class="sk-button" @click="retry">Retry</button>
  </div>
</template>
