<script setup lang="ts">
import type { ApiResult } from "../api";
import SignInLink from "./SignInLink.vue";

defineProps<{ result: ApiResult | null; loading: string }>();
defineEmits<{ retry: [] }>();
</script>

<template>
  <p v-if="!result" class="sub" role="status" aria-busy="true">{{ loading }}</p>
  <div v-else class="portal-problem" role="alert">
    <strong v-if="result.status === 401">Sign in to continue</strong>
    <strong v-else>{{ result.body?.title ?? (result.status === 0 ? "Unable to connect" : "HTTP " + result.status) }}</strong>
    <p v-if="result.body?.detail && result.status !== 401">{{ result.body.detail }}</p>
    <p v-if="result.status === 403">Your account does not have access to this view. Contact your portal operator if you need access.</p>
    <template v-if="result.status === 401">
      <p><SignInLink :result="result" /></p>
      <p>If you cannot sign in, contact your portal operator.</p>
    </template>
    <p v-if="result.status === 503">The service is temporarily unavailable. Please try again shortly.</p>
    <button v-if="result.status !== 401 && result.status !== 403" type="button" @click="$emit('retry')">Retry</button>
  </div>
</template>
