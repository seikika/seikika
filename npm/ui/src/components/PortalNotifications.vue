<script setup lang="ts">
/**
 * Read what waits on you and what happened to what you asked for.
 * @pageId notifications
 * @entry
 * @audience contributor
 * @task act-on-notifications
 * @alternative actions.run - A run's own page shows its full record, whoever it notified.
 */
import { computed, nextTick, ref, watch } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import { safeWebHref } from "@seikika/ui/entity";
import { keptInPlace } from "@seikika/ui/place";
import type { ApiResult } from "../api";
import { noticeName, wholeInbox } from "../attention";
import { titleOf } from "../catalog";
import { holdFocus } from "../focus";
import { usePortalApi, usePortalRequest } from "../requests";
import { useRequests } from "../run-requests";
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
  event?: string;
  /** The campaign that a reminder is about. */
  campaign?: string;
  /** The id of an announcement, and who made it. */
  announcement?: string;
  by?: string;
}

const props = defineProps<{ all?: boolean; settings?: boolean; announce?: boolean; announces?: boolean; data: ReportData; tick: number }>();
const emit = defineEmits<{ changed: [] }>();
const api = usePortalApi();
const path = (before?: number) => "/v1/notifications?" + new URLSearchParams({
  unread: String(!props.all), ...(before ? { before: String(before) } : {}),
});
const { result, reload, unavailable, loading } = usePortalRequest(() => props.settings || props.announce ? null : path(), { retryUnavailable: true, retainOnUnavailable: () => true, revalidate: true });
const items = ref<Notification[]>([]);
const next = ref<number | null>(null);
const problem = ref("");
/** Older ones did not come. It is said beside the button that asked for them. */
const stuck = ref(false);
const busy = ref(false);
const heading = ref<HTMLElement>();

const again = ref<HTMLElement>();
let refreshed: ReturnType<typeof holdFocus> | undefined;
function refresh() {
  refreshed = holdFocus();
  reload();
  approvals.reload();
}
/** How far the reader had gone, so that going back shows the same rows. */
const depth = keptInPlace("notifications", 0);
/** What was opened from this list. The server calls it read, and Back would find it gone from the unread ones. */
const opened = keptInPlace<Notification[]>("opened notifications", []);
/** Before the link is followed, so that the list's own place in the history keeps it. */
function open(n: Notification) {
  if (!props.all && !opened.value.some(one => one.id === n.id)) opened.value = [...opened.value, { ...n, read: true }];
  void mark(n, true);
}
watch(() => props.all, () => { opened.value = []; items.value = []; next.value = null; problem.value = ""; stuck.value = false; depth.value = 0; });
watch(() => props.tick, reload);
/** Requests that wait for this reader's approval, read or not: somebody is stuck until one is given, and then it goes. */
const approvals = usePortalRequest(() => props.settings || props.announce ? null : "/v1/notifications?limit=200",
  { retryUnavailable: false, revalidate: true, retainOnUnavailable: () => true, request: (path, init) => wholeInbox(api, path, init) });
watch(() => props.tick, approvals.reload);
const waiting = computed<Notification[]>(() => approvals.result.value?.status === 200 ? approvals.result.value.body.notifications.filter((n: Notification) => n.event === "approval") : []);
const { subjects, requesters } = useRequests(computed(() => waiting.value.slice(0, 20).flatMap(n => n.run ?? [])), () => props.data);
const more = ref<HTMLElement>();
const recheck = ref<HTMLElement>();
let checked: ReturnType<typeof holdFocus> | undefined;
function check() {
  checked = holdFocus();
  approvals.reload();
}
watch(approvals.loading, (busy) => {
  if (busy) return;
  void checked?.(() => recheck.value ?? heading.value);
  checked = undefined;
});
/** Both lists are shown at once. A request that moved from one to the other would lose the reader's place. */
const settled = computed(() => Boolean(approvals.result.value) || approvals.unavailable.value);
const unchecked = computed(() => approvals.unavailable.value || Boolean(approvals.result.value && approvals.result.value.status !== 200));
const others = computed(() => items.value.filter(n => !waiting.value.some(one => one.id === n.id)));
const titled = (n: Notification) => {
  if (!n.run) return n.title;
  const { label, rest } = noticeName(props.data, n);
  return [label, rest].filter(Boolean).join(" ");
};
watch(result, (response) => {
  if (response?.status !== 200) return;
  const fresh: Notification[] = response.body.notifications;
  const oldest = response.body.next ?? 0;
  const first = items.value.length === 0;
  // What was read here stays in place until the reader leaves. What is gone from the server goes.
  const kept = items.value.filter((n) => !fresh.some((f) => f.id === n.id) && (n.read || n.revision < oldest));
  const back = opened.value.filter(n => ![...fresh, ...kept].some(held => held.id === n.id));
  items.value = [...fresh, ...kept, ...back].sort((a, b) => b.revision - a.revision);
  if (first) {
    next.value = response.body.next;
    void deeper();
  }
});
watch(loading, (now) => {
  if (now || !refreshed) return;
  void refreshed(() => again.value ?? heading.value);
  refreshed = undefined;
});
/** Read on to where the reader was. A page that fails leaves the button to do it. */
async function deeper() {
  for (let page = 0; page < 5 && next.value != null && items.value.length < depth.value; page++) {
    const all = props.all;
    const response = await api(path(next.value)).catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
    if (response.status !== 200 || all !== props.all) return;
    append(response);
  }
}
function append(response: ApiResult) {
  const held = new Set(items.value.map((n) => n.id));
  // One that was opened from an older page can stand here already, and keeps its place by age.
  items.value = [...items.value, ...response.body.notifications.filter((n: Notification) => !held.has(n.id))].sort((a, b) => b.revision - a.revision);
  next.value = response.body.next;
}

const unread = computed(() => others.value.filter((n) => !n.read && !n.muted));
const time = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const known = (id: string) => Object.values(props.data.catalog).some(ids => ids.includes(id));
const list = ref<HTMLElement>();
/** Taking an announcement back removes it for everyone, and rows can move under the pointer, so it takes two presses. */
const asking = ref("");
/** The control beside the one that goes away: the same place in the list, or the last one in it. */
const rowAt = (at: number) => list.value?.children[Math.min(at, list.value.children.length - 1)]?.querySelector<HTMLElement>("button");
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
  } else problem.value = ["Your change was not saved.", response.body?.detail ?? "Try again."].join(" ");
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
  if (asking.value !== n.id) {
    asking.value = n.id;
    return;
  }
  asking.value = "";
  const at = others.value.indexOf(n);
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
  void giveBack(() => rowAt(at) ?? heading.value);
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
  stuck.value = false;
  const all = props.all;
  const response = await api(path(next.value)).catch((): ApiResult => ({ status: 0, body: null, snapshot: null }));
  busy.value = false;
  if (all !== props.all) return;
  if (response.status !== 200) {
    stuck.value = true;
    void giveBack();
    return;
  }
  const from = others.value.length;
  append(response);
  depth.value = items.value.length;
  // The new ones follow the last one that was read. The button is still there, but below them all.
  await nextTick();
  if ([document.body, more.value].includes(document.activeElement as HTMLElement)) (rowAt(from) ?? heading.value)?.focus();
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
    <p v-if="problem" class="portal-failure portal-inbox-problem" role="alert">{{ problem }}</p>
    <PortalNotificationSettings v-if="settings" @changed="emit('changed')" />
    <PortalAnnounce v-else-if="announce && announces" @sent="announced" />
    <PortalStatus v-else-if="!result || result.status !== 200 || !settled" :result="result?.status === 200 ? null : result" loading="Loading notifications…" @retry="reload(); approvals.reload()" />
    <template v-else>
      <p v-if="unavailable" class="portal-failure" role="alert">The list could not be updated, so newer notifications may be missing. <button ref="again" type="button" @click="refresh">Try again</button></p>
      <p v-if="unchecked" class="portal-failure" role="alert">Requests that wait for your approval could not be checked. <button ref="recheck" type="button" @click="check">Check again</button></p>
      <template v-if="waiting.length">
        <h3 class="portal-inbox-group">Waiting for your approval</h3>
        <ul class="portal-inbox-list">
          <li v-for="n in waiting" :key="n.id" class="unread">
            <div>
              <h4><a :href="runHref(n)">{{ titled(n) }}{{ n.run && subjects[n.run] ? ": " + subjects[n.run] : "" }}</a></h4>
              <p class="sub">{{ n.run && requesters[n.run] ? titleOf(data, requesters[n.run]) + " asked for this. " : "" }}Nothing happens until it is approved or rejected. <a v-if="known(n.entity)" :href="entityHref(n.entity)">{{ titleOf(data, n.entity) }}</a> · <time :datetime="n.at" :title="n.at">{{ time.format(new Date(n.at)) }}</time></p>
            </div>
          </li>
        </ul>
        <h3 v-if="others.length" class="portal-inbox-group">Everything else</h3>
      </template>
      <ul v-if="others.length" ref="list" class="portal-inbox-list">
        <li v-for="n in others" :key="n.id" :class="{ unread: !n.read && !n.muted }">
          <div>
            <h3>
              <span v-if="urgent(n)" class="portal-inbox-severity">{{ urgent(n) }}</span>
              <a v-if="n.run" :href="runHref(n)" @click="open(n)">{{ titled(n) }}</a>
              <a v-else-if="n.campaign" :href="'#campaign/' + encodeURIComponent(n.campaign)" @click="open(n)">{{ n.title }}</a>
              <span v-else>{{ n.title }}</span>
            </h3>
            <p v-if="n.body" class="portal-inbox-body">{{ n.body }}</p>
            <p v-if="host(n.link)"><a :href="host(n.link)?.href" target="_blank" rel="noopener noreferrer" @click="mark(n, true)">Open on {{ host(n.link)?.name }}</a></p>
            <p class="sub">
              {{ n.source.type === "connector" ? "Sent by " + n.source.name + (n.muted ? " (muted)" : "") : n.announcement ? "Announced by " : "This portal" }}<template v-if="n.announcement && n.by"><a v-if="known(n.by)" :href="entityHref(n.by)">{{ titleOf(data, n.by) }}</a><template v-else>{{ titleOf(data, n.by) }}</template><template v-if="known(n.entity)"> of <a :href="entityHref(n.entity)">{{ titleOf(data, n.entity) }}</a></template></template> ·
              <template v-if="!n.announcement"><a v-if="known(n.entity)" :href="entityHref(n.entity)">{{ titleOf(data, n.entity) }}</a><template v-else>{{ titleOf(data, n.entity) }}</template> · </template>
              <time :datetime="n.at" :title="n.at">{{ time.format(new Date(n.at)) }}</time>
            </p>
          </div>
          <div class="portal-inbox-actions">
            <button type="button" :aria-label="(n.read ? 'Mark as unread: ' : 'Mark as read: ') + titled(n)"
              @click="mark(n, !n.read)">{{ n.read ? "Mark as unread" : "Mark as read" }}</button>
            <button v-if="n.announcement && announces" type="button" :disabled="busy" :aria-label="(asking === n.id ? 'Take back for everyone: ' : 'Take back: ') + n.title" @click="withdraw(n)" @blur="asking = ''">{{ asking === n.id ? "Take back for everyone?" : "Take back" }}</button>
            <button v-if="n.source.name" type="button" :disabled="busy" @click="mute(n.source.name, !n.muted)">{{ n.muted ? "Unmute" : "Mute" }} {{ n.source.name }}</button>
          </div>
        </li>
      </ul>
      <p v-else-if="all && !waiting.length">Nothing yet. You will see approvals that wait on you, how your own runs ended, and messages from connected systems. Reminders of campaigns come here too.</p>
      <p v-else-if="!all">Nothing {{ waiting.length ? "else is " : "" }}unread. <a href="#notifications?view=all">Show all notifications</a></p>
      <p v-if="stuck" class="portal-failure" role="alert">Older notifications could not be loaded. Try again.</p>
      <button v-if="next != null" ref="more" type="button" :disabled="busy" @click="older">Show older</button>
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
.portal-inbox-problem { position: sticky; inset-block-start: 8px; z-index: 2; }
.portal-inbox-group { margin: 16px 0 6px; font-size: 1rem; }
.portal-inbox-list h3, .portal-inbox-list h4 {
  margin: 0 0 4px; font-size: 1rem; font-weight: 400; color: inherit; letter-spacing: normal; text-transform: none;
}
.portal-inbox-list li.unread :is(h3, h4) { font-weight: 650; }
.portal-inbox-list p { margin-block: 0 4px; }
.portal-inbox-body { white-space: pre-line; }
.portal-inbox-severity {
  margin-inline-end: 6px; padding: 1px 6px; font-size: .8rem; font-weight: 650;
  color: var(--fail); border: 1px solid var(--fail); border-radius: 4px;
}
</style>
