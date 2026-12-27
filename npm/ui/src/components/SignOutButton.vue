<script setup lang="ts">
import { ref } from "vue";
import { csrfToken, expectSession } from "../api";
import { usePortalApi } from "../requests";

const api = usePortalApi();
// Only browser sign-in sets this cookie: a proxy's session is the proxy's to end.
const session = csrfToken() !== null;
const problem = ref("");
async function signOut() {
  problem.value = "";
  // This page ends the session itself, and loading it again would stop the way out.
  expectSession(false);
  const response = await api("/auth/logout", { method: "POST" }).catch(() => null);
  if (response?.status === 200) return location.assign(response.body.location);
  expectSession(true);
  problem.value = "You are still signed in. " + (response?.body?.detail ?? "Try again.");
}
</script>

<template>
  <button v-if="session" type="button" class="sk-button" @click="signOut">Sign out</button>
  <span v-if="problem" class="portal-failure" role="alert">{{ problem }}</span>
</template>
