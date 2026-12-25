<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import { usePortalRequest } from "../requests";
import { cpu, memory, use, type Activity, type Log, type Workload, type Workloads } from "../workloads";

// Read from the cluster when someone opens it, and again only when they ask: nothing here is stored.
const props = defineProps<{ id: string; workload: Workload; logs: Workloads["logs"] }>();
const open = ref(false);
const picked = ref<{ pod: string; container: string } | null>(null);
const previous = ref(false);
const lines = ref(200);

const address = (read: string, query: Record<string, string> = {}) =>
  "/v1/entities/" + encodeURIComponent(props.id) + "/workloads/" + read + "?" + new URLSearchParams({ workload: props.workload.id, ...query });
const activity = usePortalRequest(() => open.value ? address("activity") : null);
const log = usePortalRequest(() => open.value && picked.value
  ? address("logs", { ...picked.value, previous: String(previous.value), lines: String(lines.value) })
  : null);

const now = computed(() => activity.result.value?.status === 200 ? activity.result.value.body as Activity : null);
const printed = computed(() => log.result.value?.status === 200 ? log.result.value.body as Log : null);
const refusal = (r: typeof activity.result.value) => r && r.status !== 200
  ? (r.body as { detail?: string } | null)?.detail ?? "The cluster could not be read" : null;
const containers = computed(() => (now.value?.pods ?? []).flatMap(p => p.containers.map(c => ({ pod: p.name, ...c }))));
const chosen = computed(() => containers.value.find(c => c.pod === picked.value?.pod && c.name === picked.value?.container));

function show(pod: string, container: string) {
  previous.value = false;
  picked.value = { pod, container };
}

// The newest lines are at the end.
const text = ref<HTMLElement | null>(null);
watch(printed, () => nextTick(() => { if (text.value) text.value.scrollTop = text.value.scrollHeight; }));
const time = (at: string) => new Date(at).toLocaleString();
</script>

<template>
  <details @toggle="open = ($event.target as HTMLDetailsElement).open">
    <summary>Events, CPU and memory{{ logs === true ? ", and logs" : "" }}</summary>
    <p class="sub" role="status">
      <template v-if="activity.loading.value">Reading the cluster…</template>
      <template v-else-if="refusal(activity.result.value)">{{ refusal(activity.result.value) }}. </template>
      <template v-else-if="now">Read from the cluster <time :datetime="now.read_at">{{ time(now.read_at) }}</time>. </template>
      <button v-if="!activity.loading.value" type="button" @click="activity.reload">Read again</button>
    </p>
    <template v-if="now">
      <p v-if="now.missing.usage" class="sub">CPU and memory use: {{ now.missing.usage }}</p>
      <div v-if="containers.length" class="portal-table-wrap" tabindex="0" role="region" :aria-label="'Containers of ' + workload.name">
        <table class="portal-table">
          <thead><tr><th scope="col">Container</th><th v-if="logs === true" scope="col">Log</th><th scope="col">State</th><th scope="col">Restarts</th><th scope="col">CPU</th><th scope="col">Memory</th></tr></thead>
          <tbody>
            <tr v-for="c in containers" :key="c.pod + '/' + c.name">
              <th scope="row">{{ c.name }}<template v-if="c.init"> (init)</template> <span class="sub">{{ c.pod }}</span></th>
              <td v-if="logs === true"><button type="button" :aria-label="'Show the log of ' + c.name + ' in ' + c.pod" @click="show(c.pod, c.name)">Show</button></td>
              <td>{{ c.reason ?? c.state ?? "not started" }}</td>
              <td>{{ c.restarts }}</td>
              <td>{{ use(c.cpuMillicores, cpu) }}</td>
              <td>{{ use(c.memoryBytes, memory) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="sub">It has no pods now.</p>
      <p v-if="now.podCount > now.pods.length" class="sub">Showing {{ now.pods.length }} of {{ now.podCount }} pods, those that are not ready first.</p>
      <p v-if="logs && logs !== true" class="sub">Logs: <DataValue :value="logs" /></p>

      <div v-if="picked" class="portal-workload-log">
        <h4>Log of {{ picked.container }} <span class="sub">{{ picked.pod }}</span></h4>
        <div class="portal-log-options">
          <label>Newest lines <select v-model.number="lines"><option :value="200">200</option><option :value="1000">1000</option><option :value="2000">2000</option></select></label>
          <label v-if="chosen?.previous || previous"><input v-model="previous" type="checkbox"> Before the last restart</label>
          <button type="button" @click="log.reload">Read again</button>
          <button type="button" @click="picked = null">Close</button>
        </div>
        <p class="sub" role="status">
          <template v-if="log.loading.value">Reading the log…</template>
          <template v-else-if="refusal(log.result.value)">{{ refusal(log.result.value) }}.</template>
          <template v-else-if="printed?.problem">{{ printed.problem }}</template>
          <template v-else-if="printed && !printed.text">The log is empty.</template>
          <template v-else-if="printed?.cut">Only the newest 256 KiB of these lines are shown.</template>
        </p>
        <pre v-if="printed?.text" ref="text" tabindex="0" role="region" :aria-label="'Log of ' + picked.container">{{ printed.text }}</pre>
      </div>

      <h4>Events</h4>
      <p v-if="now.missing.events" class="sub">{{ now.missing.events }}</p>
      <p v-else-if="!now.events.length" class="sub">None. Kubernetes keeps an event for an hour unless the cluster says otherwise.</p>
      <ul v-else class="portal-workload-problems portal-workload-events">
        <li v-for="(e, i) in now.events" :key="i" :data-severity="e.type === 'Warning' ? 'warning' : 'normal'">
          <strong>{{ e.reason }}</strong> {{ e.message }}
          <template v-if="e.withheld">The rest can quote a container, so it is for those who may read its logs.</template>
          <span class="sub">{{ e.object }}<template v-if="e.count > 1">, {{ e.count }} times</template><template v-if="e.lastAt">, <time :datetime="e.lastAt">{{ time(e.lastAt) }}</time></template></span>
        </li>
      </ul>
      <p v-if="now.eventCount > now.events.length" class="sub">Showing the newest {{ now.events.length }} of {{ now.eventCount }}.</p>
    </template>
  </details>
</template>
