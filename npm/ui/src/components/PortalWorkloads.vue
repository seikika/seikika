<script setup lang="ts">
import { computed, watch } from "vue";
import Badge from "@seikika/ui/components/Badge.vue";
import Callout from "@seikika/ui/components/Callout.vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { usePortalRequest } from "../requests";
import PortalWorkloadLive from "./PortalWorkloadLive.vue";
import { distinct, isWeb, needsAttention, tones, type Workload, type Workloads } from "../workloads";

const props = defineProps<{ id: string; snapshot?: string | number | null; refreshes: number }>();
const { result, reload } = usePortalRequest(() => "/v1/entities/" + encodeURIComponent(props.id) + "/workloads");
// A refresh that found nothing new publishes no snapshot, but the clusters were read again.
watch(() => [props.snapshot, props.refreshes], () => reload());

const body = computed(() => result.value?.status === 200 ? result.value.body as Workloads : null);
const items = computed<Workload[]>(() => Array.isArray(body.value?.items) ? body.value.items : []);
const withheld = computed(() => body.value && !Array.isArray(body.value.items) ? body.value.items : null);
const attention = computed(() => items.value.filter(needsAttention).length);
const unread = computed(() => [...new Set(items.value.flatMap(w => w.unread))]);
// Kinds without workloads answer with no selection, and show nothing here.
const shown = computed(() => body.value && (body.value.selection || body.value.problem || withheld.value));
const failed = computed(() => result.value && ![0, 200, 401, 404].includes(result.value.status));

const time = (at: string) => new Date(at).toLocaleString();
const ready = (w: Workload) => w.replicas ? w.replicas.ready + " of " + w.replicas.desired + " ready" : null;
</script>

<template>
  <p v-if="failed" class="sub" role="status">Workloads could not be loaded. <button type="button" @click="reload">Retry workloads</button></p>
  <SectionCard v-else-if="body && shown" title="Workloads" class="portal-workloads">
    <p v-if="withheld" class="sub">What this runs: <DataValue :value="withheld" /></p>
    <Callout v-else-if="body.problem" tone="warning" title="Workloads cannot be shown">Reason: {{ body.problem }}.</Callout>
    <template v-else>
      <p>
        {{ body.total }} {{ body.total === 1 ? "workload" : "workloads" }}<template v-if="attention">, <strong>{{ attention }} {{ attention === 1 ? "needs" : "need" }} attention</strong></template>
        <span class="sub"> · Kubernetes labels <code>{{ body.selection?.selector }}</code><template v-if="body.selection?.namespace"> in namespace <code>{{ body.selection.namespace }}</code></template></span>
      </p>
      <p v-if="!body.clusters.length" class="sub">This portal reads no Kubernetes cluster yet. A portal operator can add one with the Kubernetes connector.</p>
      <ul v-else class="portal-clusters sub">
        <li v-for="c in body.clusters" :key="c.connector">
          {{ c.cluster ?? c.connector }}: <template v-if="c.last_read">read <time :datetime="c.last_read">{{ time(c.last_read) }}</time></template><template v-else>not read by its connector yet</template>
          <strong v-if="c.stale"> · older than it should be, so this may be out of date</strong>
        </li>
      </ul>
      <p v-if="body.clusters.length && !body.total">Nothing in these clusters carries the labels. Check that the workloads or their pods are labelled.</p>
      <article v-for="w in items" :key="w.id" class="portal-workload">
        <h3>
          <Badge :tone="tones[w.status]">{{ w.status }}</Badge>
          <a v-if="w.url" :href="w.url" rel="noreferrer">{{ w.name }}</a><template v-else>{{ w.name }}</template>
          <span class="sub">{{ w.kind }}<template v-if="w.controller"> of {{ w.controller }}</template> · {{ w.cluster }}/{{ w.namespace }}<template v-if="ready(w)"> · {{ ready(w) }}</template></span>
        </h3>
        <ul v-if="w.problems.length" class="portal-workload-problems">
          <li v-for="p in distinct(w.problems)" :key="p.reason + p.objects[0] + p.container" :data-severity="p.severity">
            <strong>{{ p.reason }}</strong> {{ p.message }}
            <span class="sub">{{ p.objects[0] }}<template v-if="p.objects.length > 1"> and {{ p.objects.length - 1 }} more</template><template v-if="p.container">, container {{ p.container }}</template></span>
            <span v-if="p.detail" class="portal-workload-detail sub">{{ p.detail }}</span>
          </li>
        </ul>
        <p v-if="w.schedule" class="sub">
          Runs at <code>{{ w.schedule.cron }}</code><template v-if="w.schedule.timeZone"> ({{ w.schedule.timeZone }})</template><template v-if="w.schedule.suspended">, suspended</template><template v-if="w.schedule.recent[0]">. Last run {{ w.schedule.recent[0].status }}<template v-if="w.schedule.recent[0].finishedAt">, <time :datetime="w.schedule.recent[0].finishedAt">{{ time(w.schedule.recent[0].finishedAt) }}</time></template></template>
        </p>
        <details>
          <summary>{{ w.podCount }} {{ w.podCount === 1 ? "pod" : "pods" }}<template v-if="w.services.length">, {{ w.services.length }} {{ w.services.length === 1 ? "service" : "services" }}</template></summary>
          <table v-if="w.pods.length" class="portal-list" :aria-label="'Pods of ' + w.name">
              <thead><tr><th scope="col">Pod</th><th scope="col">State</th><th scope="col">Ready</th><th scope="col">Restarts</th><th scope="col">Started</th></tr></thead>
              <tbody>
                <tr v-for="p in w.pods" :key="p.name">
                  <th scope="row">{{ p.name }}</th>
                  <td data-label="State">{{ p.reason ?? p.phase }}</td>
                  <td data-label="Ready">{{ p.readyContainers }}/{{ p.containers }}</td>
                  <td data-label="Restarts">{{ p.restarts }}</td>
                  <td data-label="Started" :data-empty="p.startedAt ? undefined : ''"><time v-if="p.startedAt" :datetime="p.startedAt">{{ time(p.startedAt) }}</time></td>
                </tr>
              </tbody>
          </table>
          <p v-if="w.podCount > w.pods.length" class="sub">Showing {{ w.pods.length }} of {{ w.podCount }} pods, those that are not ready first.</p>
          <dl>
            <template v-if="w.images.length"><dt>Images</dt><dd v-for="image in w.images" :key="image"><code>{{ image }}</code></dd></template>
            <template v-if="w.services.length"><dt>Services</dt><dd v-for="s in w.services" :key="s.name">{{ s.name }} <span class="sub">{{ s.type }} {{ s.ports.join(", ") }}</span></dd></template>
            <template v-if="w.ingresses.length"><dt>Addresses</dt>
              <template v-for="i in w.ingresses" :key="i.name"><dd v-for="a in i.addresses" :key="a"><a v-if="isWeb(a)" :href="a" rel="noreferrer">{{ a }}</a><code v-else>{{ a }}</code> <span class="sub">{{ i.name }}</span></dd></template>
            </template>
            <template v-if="w.autoscaler"><dt>Autoscaler</dt><dd>{{ w.autoscaler.current }} replicas now, between {{ w.autoscaler.min }} and {{ w.autoscaler.max }}</dd></template>
          </dl>
        </details>
        <PortalWorkloadLive v-if="w.reads.includes('activity')" :id="id" :workload="w" :logs="w.reads.includes('logs') ? body.logs : null" />
      </article>
      <p v-if="body.total > items.length" class="sub">Showing the first {{ items.length }} of {{ body.total }}, those that need attention first.</p>
      <p v-if="unread.length" class="sub">The connector may not read {{ unread.join(", ") }}, so they are left out.</p>
    </template>
  </SectionCard>
</template>
