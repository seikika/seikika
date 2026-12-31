<script setup lang="ts">
/**
 * Find out who changed something, and who was refused.
 * @pageId audit-log
 * @entry
 * @audience operator
 * @task review-access
 * @alternative operations - Operations shows what is wrong with the portal, not who did what.
 */
import { computed, ref, watch } from "vue";
import PageHeader from "@seikika/ui/components/PageHeader.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { EVENTS, OUTCOMES, doer, particulars, type AuditEvent } from "../audit";
import { runLink } from "../attention";
import type { ApiResult } from "../api";
import { usePortalApi, usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ query: Record<string, string | undefined> }>();
const FILTERS = ["event", "outcome", "actor", "target"] as const;
const chosen = computed(() => FILTERS.flatMap(name => props.query[name] ? [[name, props.query[name]!] as const] : []));
const path = (before?: number) => "/v1/audit?" + new URLSearchParams([...chosen.value.map(pair => [...pair]), ...(before ? [["before", String(before)]] : [])]);

const api = usePortalApi();
const { result, reload } = usePortalRequest(() => path());
const events = ref<AuditEvent[]>([]);
const next = ref<number | null>(null);
const busy = ref(false);
const stuck = ref(false);
watch(result, answer => {
  if (answer?.status !== 200) return;
  events.value = answer.body.events;
  next.value = answer.body.next;
  stuck.value = false;
}, { immediate: true });

async function older() {
  if (next.value == null || busy.value) return;
  busy.value = true;
  const asked = result.value;
  const answer = await api(path(next.value)).catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  // Another choice was made meanwhile.
  if (asked !== result.value) return;
  stuck.value = answer.status !== 200;
  if (stuck.value) return;
  events.value = [...events.value, ...answer.body.events];
  next.value = answer.body.next;
}

/** The address holds what was chosen, so a view can be sent to somebody and Back undoes it. */
function choose(submitted: Event) {
  const form = new FormData(submitted.target as HTMLFormElement);
  const given = FILTERS.map(name => [name, String(form.get(name) ?? "").trim()]).filter(([, value]) => value);
  location.hash = "audit-log" + (given.length ? "?" + new URLSearchParams(given) : "");
}
const when = (at: string) => new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "medium" });
function href(event: AuditEvent): string | undefined {
  const target = event.target;
  const entity = event.detail?.entity;
  if (target?.startsWith("run_") && typeof entity === "string") return runLink(target, entity);
  // Only what exists for sure: an entity that somebody asked for may never have.
  if (["field.write", "entity.refresh", "action.run"].includes(event.event) && event.outcome === "success" && target) return "#entity/" + encodeURIComponent(target);
}
</script>

<template>
  <div class="view">
    <PageHeader heading="h2" title="Audit log" />
    <p class="sub">Who changed something in this portal, and who was refused. It names things and never holds their values.</p>
    <form :key="path()" class="portal-audit-filter" role="search" aria-label="Filter the audit log" @submit.prevent="choose">
      <label>What was tried
        <select name="event" :value="query.event ?? ''">
          <option value="">Anything</option>
          <option v-for="(name, id) in EVENTS" :key="id" :value="id">{{ name }}</option>
        </select>
      </label>
      <label>Result
        <select name="outcome" :value="query.outcome ?? ''">
          <option value="">Any</option>
          <option v-for="id in Object.keys(OUTCOMES)" :key="id" :value="id">{{ id === "unknown" ? "Not known" : OUTCOMES[id as AuditEvent["outcome"]] }}</option>
        </select>
      </label>
      <label>Who <input name="actor" :value="query.actor ?? ''" placeholder="user:ana" autocomplete="off" spellcheck="false"></label>
      <label>To what <input name="target" :value="query.target ?? ''" placeholder="component:checkout" autocomplete="off" spellcheck="false"></label>
      <button type="submit" class="sk-button">Filter</button>
      <a v-if="chosen.length" href="#audit-log">Show everything</a>
    </form>
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Loading the audit log…" @retry="reload" />
    <SectionCard v-else title="Events" heading="h3">
      <p v-if="!events.length" class="sub" role="status">{{ chosen.length ? "No event matches. Who and what have to be written in full, such as user:ana." : "Nothing has been recorded yet." }}</p>
      <template v-else>
        <table class="portal-list portal-audit">
          <thead><tr><th scope="col">When</th><th scope="col">Who</th><th scope="col">What was tried</th><th scope="col">To what</th><th scope="col">Result</th></tr></thead>
          <tbody>
            <tr v-for="event in events" :key="event.seq">
              <td><time :datetime="event.at">{{ when(event.at) }}</time></td>
              <td>{{ doer(event) }}</td>
              <td>
                <details>
                  <summary>{{ EVENTS[event.event] ?? event.event }}{{ event.count > 1 ? `, ${event.count.toLocaleString()} times` : "" }}</summary>
                  <dl>
                    <template v-for="[name, value] in particulars(event)" :key="name"><dt>{{ name }}</dt><dd>{{ value }}</dd></template>
                  </dl>
                </details>
              </td>
              <td><a v-if="href(event)" :href="href(event)">{{ event.target }}</a><template v-else>{{ event.target ?? "" }}</template></td>
              <td :data-outcome="event.outcome">{{ OUTCOMES[event.outcome] ?? event.outcome }}</td>
            </tr>
          </tbody>
        </table>
        <p v-if="stuck" class="sub" role="alert">Older events could not be loaded. Try again.</p>
        <button v-if="next != null" type="button" class="sk-button" :aria-disabled="busy" @click="older">{{ busy ? "Loading…" : "Show older events" }}</button>
      </template>
    </SectionCard>
  </div>
</template>

<style scoped>
.portal-audit-filter { display: flex; flex-wrap: wrap; align-items: end; gap: 0.75rem; margin-block: 1rem; }
.portal-audit-filter label { display: grid; gap: 0.25rem; }
.portal-audit-filter :is(select, input) { min-height: 2.25rem; max-width: 16rem; }
.portal-audit [data-outcome="refused"], .portal-audit [data-outcome="failed"] { font-weight: 600; }
.portal-audit dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 0.125rem 0.75rem; margin-block: 0.5rem; }
.portal-audit dd { margin: 0; }
</style>
