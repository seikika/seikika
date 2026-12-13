<script setup lang="ts">
import type { Verification } from "../lib/verification";
defineProps<{ result: Verification; detail?: boolean }>();
</script>

<template>
  <div class="decision" :data-verdict="result.decision">
    <strong class="decision-label">{{ result.label }}</strong>
    <span v-if="result.basis === 'unavailable'"> · Missing evidence</span>
    <span v-else-if="result.owner"> · Exemption owner · {{ result.owner }}</span>
    <span v-else-if="result.selection"> · {{ result.selection }}</span>
    <p v-if="detail" class="obligation">{{ result.obligation }}</p>
    <p v-if="detail && result.why">{{ result.why }}</p>
    <p v-if="result.observed.length" class="observed">{{ result.observed.join(" · ") }}</p>
    <template v-if="result.basis !== 'unavailable'">
      <p v-for="reason in result.reasons" :key="reason">{{ reason }}</p>
    </template>
    <p v-if="result.fix" class="guidance">{{ result.fix }}</p>
    <template v-if="detail">
      <dl>
        <dt>Clause</dt><dd>{{ result.clause }}</dd>
        <dt>Approved edition · SHA-256</dt><dd><code>{{ result.edition }}</code></dd>
      </dl>
      <details>
        <summary>Inspect evidence and replay instructions</summary>
        <dl>
          <dt>Decision basis</dt><dd>{{ result.basis }}</dd>
          <dt>Measurement contract</dt><dd>{{ result.contract }}</dd>
          <dt v-if="result.revision">Expected snapshot · SHA-256</dt><dd v-if="result.revision"><code>{{ result.revision }}</code></dd>
          <dt v-if="result.signer">Required public key</dt><dd v-if="result.signer"><code>{{ result.signer }}</code></dd>
          <dt v-if="result.receipt">Measurement receipt · SHA-256</dt><dd v-if="result.receipt"><code>{{ result.receipt }}</code></dd>
          <dt>Approved roster · SHA-256</dt><dd><code>{{ result.roster }}</code></dd>
          <dt>Verifier · OpenClauseSpec profile</dt><dd>{{ result.verifier }} · {{ result.profile }}</dd>
        </dl>
        <p>Use the original clause, approved roster and archived inputs. Compare both approval digests with the ones you trust before replaying. This report shows the recorded decision.</p>
        <code>seikika-verify assess clause.yaml roster.json --edition {{ result.edition }} --roster-sha256 {{ result.roster }} --json</code>
      </details>
    </template>
  </div>
</template>

<style scoped>
.decision{min-width:0;max-width:68ch;overflow-wrap:anywhere;font-size:15px;line-height:1.55;color:var(--fg);margin:8px 0}
.decision-label{display:inline-block;border-radius:6px;border:1px solid;padding:2px 9px}
[data-verdict=pass] .decision-label{color:var(--pass)}
[data-verdict=fail] .decision-label{color:var(--fail)}
[data-verdict=unknown] .decision-label{border-style:dashed}
[data-verdict=not_applicable] .decision-label{color:var(--muted)}
p,dl{margin:8px 0}
.obligation{font-weight:650;font-size:18px}
.observed,.guidance{font-size:14px}
.guidance{border-top:1px solid var(--line);padding-top:8px}
dt{font-size:13px;font-weight:600;margin-top:8px}
dd{margin:0}
code{display:block;font-size:13px;white-space:normal;overflow-wrap:anywhere}
summary{cursor:pointer;color:var(--fg);text-decoration:underline;padding:6px 0}
</style>
