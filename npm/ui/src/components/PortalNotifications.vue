<script setup lang="ts">
/**
 * Read what waits on you and what happened to what you asked for.
 * @pageId notifications
 * @audience contributor
 * @task act-on-notifications
 * @alternative actions.run - A run's own page shows its full record, whoever it notified.
 */
import { computed, ref, watch } from "vue";
import { safeWebHref } from "@seikika/ui/entity";
import type { ApiResult } from "../api";
import { holdFocus } from "../focus";
import { usePortalApi, usePortalRequest } from "../requests";
import PortalAnnounce from "./PortalAnnounce.vue";
import PortalNotificationSettings from "./PortalNotificationSettings.vue";
import PortalStatus from "./PortalStatus.vue";

interface Notification {
  id: string;
  revision: number;
  entity: string;
  at: string;
  read: boolean;
  muted?: boolean;
  source: { type: "portal" | "connector"; name?: string };
  title: string;
  body?: string;
  severity?: string;
  link?: string;
  run?: string;
  /** The id of an announcement, and who made it. */
  announcement?: string;
  by?: string;
}

const props = defineProps<{ all?: boolean; settings?: boolean; announce?: boolean; announces?: boolean; tick: number }>();
const emit = defineEmits<{ changed: [] }>();
const api = usePortalApi();
const path = (before?: number) => "/v1/notifications?" + new URLSearchParams({
  unread: String(!props.all), ...(before ? { before: String(before) } : {}),
});
const { result, reload } = usePortalRequest(() => props.settings || props.announce ? null : path(), { retryUnavailable: true, retainOnUnavailable: () => true, revalidate: true });
const items = ref<Notification[]>([]);
const next = ref<number | null>(null);
const problem = ref("");
const busy = ref(false);
const heading = ref<HTMLElement>();

watch(() => props.all, () => { items.value = []; next.value = null; problem.value = ""; });
watch(() => props.tick, reload);
watch(result, (response) => {
  if (response?.status !== 200) return;
  const fresh: Notification[] = response.body.notifications;
  const oldest = response.body.next ?? 0;
  const first = items.value.length === 0;
  // What was read here stays in place until the reader leaves. What is gone from the server goes.
  const kept = items.value.filter((n) => !fresh.some((f) => f.id === n.id) && (n.read || n.revision < oldest));
  items.value = [...fresh, ...kept].sort((a, b) => b.revision - a.revision);
  if (first) next.value = response.body.next;
});

const unread = computed(() => items.value.filter((n) => !n.read && !n.muted));
const time = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const entityHref = (id: string) => "#entity/" + encodeURIComponent(id);
const runHref = (n: Notification) => "#actions?" + new URLSearchParams({ run: n.run ?? "", entity: n.entity });
const host = (link?: string) => {
  const href = safeWebHref(link);
  return href === undefined ? undefined : { href, name: new URL(href).host };
};
// The portal's own notifications say in words why they matter; a connector's needs its label.
const urgent = (n: Notification) => n.source.type === "portal" ? "" : n.severity === "critical" ? "Critical" : n.severity === "high" ? "High" : "";

async function send(body: unknown, done: () => void, route = "/v1/notifications/read") {
  const giveBack = holdFocus();
  busy.value = true;
  problem.value = "";
  const response = await api(route, { method: "POST", body: JSON.stringify(body) })
    .catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (response.status === 204 || response.status === 200) {
    done();
    emit("changed");
  } else problem.value = response.body?.detail ?? "Your change was not saved. Try again.";
  void giveBack(() => heading.value);
}
function mark(n: Notification, read: boolean) {
  if (n.read === read) return;
  void send({ notifications: [{ id: n.id, revision: n.revision }], read }, () => { n.read = read; });
}
function markAll() {
  const through = items.value[0]?.revision;
  void send({ through }, () => { for (const n of items.value) n.read = true; });
}
function mute(name: string, muted: boolean) {
  void send(muted ? { mute: [name] } : { unmute: [name] }, () => {
    for (const n of items.value) if (n.source.name === name) n.muted = muted;
  }, "/v1/notifications/settings");
}
async function withdraw(n: Notification) {
  const giveBack = holdFocus();
  busy.value = true;
  problem.value = "";
  const response = await api("/v1/announcements/" + encodeURIComponent(n.announcement!), { method: "DELETE" })
    .catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (response.status === 204) {
    items.value = items.value.filter((i) => i.id !== n.id);
    emit("changed");
  } else problem.value = response.body?.detail ?? "The announcement was not taken back. Try again.";
  void giveBack(() => heading.value);
}
function announced() {
  location.hash = "notifications?view=all";
  emit("changed");
}
async function older() {
  if (next.value == null) return;
  const giveBack = holdFocus();
  busy.value = true;
  problem.value = "";
  const all = props.all;
  const response = await api(path(next.value)).catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (all !== props.all) return;
  if (response.status !== 200) {
    problem.value = "Older notifications could not be loaded. Try again.";
    return;
  }
  const known = new Set(items.value.map((n) => n.id));
  items.value.push(...response.body.notifications.filter((n: Notification) => !known.has(n.id)));
  next.value = response.body.next;
  // The new ones follow the last one that was read.
  void giveBack(() => heading.value);
}
</script>

<template>
  <section class="view portal-inbox" aria-labelledby="notifications-heading">
    <h2 id="notifications-heading" ref="heading" tabindex="-1">Notifications</h2>
    <div class="portal-inbox-tools">
      <nav aria-label="Filter notifications">
        <a href="#notifications" :aria-current="all || settings || announce ? undefined : 'page'">Unread</a>
        <a href="#notifications?view=all" :aria-current="all ? 'page' : undefined">All</a>
        <a href="#notifications?view=settings" :aria-current="settings ? 'page' : undefined">Settings</a>
        <a v-if="announces" href="#notifications?view=announce" :aria-current="announce ? 'page' : undefined">Announce</a>
      </nav>
      <button v-if="unread.length && !settings && !announce" type="button" :disabled="busy" @click="markAll">Mark all as read</button>
    </div>
    <p v-if="problem" class="portal-failure" role="alert">{{ problem }}</p>
    <PortalNotificationSettings v-if="settings" @changed="emit('changed')" />
    <PortalAnnounce v-else-if="announce && announces" @sent="announced" />
    <PortalStatus v-else-if="!result || result.status !== 200" :result="result" loading="Loading notifications…" @retry="reload" />
    <template v-else>
      <ul v-if="items.length" class="portal-inbox-list">
        <li v-for="n in items" :key="n.id" :class="{ unread: !n.read && !n.muted }">
          <div>
            <h3>
              <span v-if="urgent(n)" class="portal-inbox-severity">{{ urgent(n) }}</span>
              <a v-if="n.run" :href="runHref(n)" @click="mark(n, true)">{{ n.title }}</a>
              <span v-else>{{ n.title }}</span>
            </h3>
            <p v-if="n.body" class="portal-inbox-body">{{ n.body }}</p>
            <p v-if="host(n.link)"><a :href="host(n.link)?.href" target="_blank" rel="noopener noreferrer" @click="mark(n, true)">Open on {{ host(n.link)?.name }}</a></p>
            <p class="sub">
              {{ n.source.type === "connector" ? "Sent by " + n.source.name + (n.muted ? " (muted)" : "") : n.announcement ? "Announced by " + n.by : "This portal" }} ·
              <template v-if="!n.announcement"><a :href="entityHref(n.entity)">{{ n.entity }}</a> · </template>
              <time :datetime="n.at" :title="n.at">{{ time.format(new Date(n.at)) }}</time>
            </p>
          </div>
          <div class="portal-inbox-actions">
            <button type="button" :aria-label="(n.read ? 'Mark as unread: ' : 'Mark as read: ') + n.title"
              @click="mark(n, !n.read)">{{ n.read ? "Mark as unread" : "Mark as read" }}</button>
            <button v-if="n.announcement && announces" type="button" :disabled="busy" :aria-label="'Take back: ' + n.title" @click="withdraw(n)">Take back</button>
            <button v-if="n.source.name" type="button" :disabled="busy" @click="mute(n.source.name, !n.muted)">{{ n.muted ? "Unmute" : "Mute" }} {{ n.source.name }}</button>
          </div>
        </li>
      </ul>
      <p v-else-if="all">Nothing yet. You will see approvals that wait on you, how your own runs ended, and messages from connected systems.</p>
      <p v-else>You have read everything. <a href="#notifications?view=all">Show all notifications</a></p>
      <button v-if="next != null" type="button" :disabled="busy" @click="older">Show older</button>
    </template>
  </section>
</template>

<style scoped>
.portal-inbox { max-width: 48rem; overflow-wrap: anywhere; }
.portal-inbox-tools { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; min-block-size: 44px; }
.portal-inbox-tools nav { display: flex; gap: 16px; }
.portal-inbox-tools a { display: inline-flex; align-items: center; min-block-size: 36px; }
.portal-inbox-tools a[aria-current="page"] { font-weight: 650; }
.portal-inbox button { min-height: 36px; padding-inline: 12px; font: inherit; white-space: nowrap; }
.portal-inbox-list { list-style: none; margin: 0 0 12px; padding: 0; border-block-start: 1px solid var(--line); }
.portal-inbox-list li {
  display: flex; flex-wrap: wrap; align-items: start; justify-content: space-between; gap: 8px 16px;
  max-width: none; padding: 12px; border-block-end: 1px solid var(--line); border-inline-start: 3px solid transparent;
}
.portal-inbox-list li.unread { border-inline-start-color: var(--accent); background: var(--card); }
.portal-inbox-list li > div:first-child { flex: 1 1 18rem; min-width: 0; }
.portal-inbox-actions { display: flex; flex-wrap: wrap; gap: 8px; }
.portal-inbox-list h3 {
  margin: 0 0 4px; font-size: 1rem; font-weight: 400; color: inherit; letter-spacing: normal; text-transform: none;
}
.portal-inbox-list li.unread h3 { font-weight: 650; }
.portal-inbox-list p { margin-block: 0 4px; }
.portal-inbox-body { white-space: pre-line; }
.portal-inbox-severity {
  margin-inline-end: 6px; padding: 1px 6px; font-size: .8rem; font-weight: 650;
  color: var(--fail); border: 1px solid var(--fail); border-radius: 4px;
}
</style>
