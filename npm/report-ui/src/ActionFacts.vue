<script setup lang="ts">
/** Where an action comes from, what runs it, and who may request and approve it. */
import { sourceLabel } from "./lib/federation";
import { kindTitle } from "./lib/kind-title";
import type { ReportAction, ReportData } from "./types";

defineProps<{ data: ReportData; action: ReportAction }>();
</script>

<template>
  <dl class="action-facts">
    <dt>Owning portal</dt><dd>{{ sourceLabel(data, action.source) || action.portal?.name || "Local portal" }}</dd>
    <dt>Target kind</dt><dd>{{ kindTitle(data, action.kind) }}</dd>
    <dt>Executor</dt><dd><code>{{ action.executor }}</code></dd>
    <template v-if="action.permission"><dt>Required permission</dt><dd><code>{{ action.permission }}</code></dd></template>
    <template v-if="action.approval"><dt>Approval policy</dt><dd><code>{{ action.approval }}</code></dd></template>
  </dl>
  <p><a href="https://seikika.com/operators/actions/">Define and test an action</a></p>
</template>
