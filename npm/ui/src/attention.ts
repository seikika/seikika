import type { ReportData } from "@seikika/astro-report/types";
import { lifecycleTone, words } from "@seikika/ui/entity";
import type { PortalApi } from "./api";
import { fieldsOf, missingReferences, titleOf } from "./catalog";

export interface Notice {
  id: string; entity: string; title: string; read: boolean; at?: string; body?: string; muted?: boolean;
  event?: string; state?: string; severity?: string; run?: string; source: { type: string; name?: string };
}
export interface Waiting { id: string; action: string; entity: string; state: string; requested_by?: string; pending_approvers?: string[]; started?: string }
/** One thing to do: a link to where it is done, what is the matter, and how pressing it is. */
export interface Attention { key: string; label: string; href: string; detail: string; tag: string; tone: "danger" | "warning" | "neutral" }

/** How many pages of an inbox are read before the reader is told that older messages were not. */
const INBOX_PAGES = 5;
/** The inbox in one answer. Newer messages can push a request that still waits off the first page. */
export async function wholeInbox(api: PortalApi, path: string, init?: Parameters<PortalApi>[1]): ReturnType<PortalApi> {
  const first = await api(path, init);
  if (first.status !== 200 || first.body.next == null) return first;
  const notifications: Notice[] = [...first.body.notifications];
  let next: number | null = first.body.next;
  for (let page = 1; page < INBOX_PAGES && next != null; page++) {
    // Without its own headers: the entity tag of the first page says nothing about this one.
    const more = await api(`${path}&before=${next}`, { signal: init?.signal });
    if (more.status !== 200) return more;
    notifications.push(...more.body.notifications);
    next = more.body.next ?? null;
  }
  return { ...first, etag: undefined, body: { ...first.body, notifications, next } };
}

const entityHref = (id: string) => "#entity/" + encodeURIComponent(id);
export const runLink = (run: string, entity: string) => "#actions?" + new URLSearchParams({ run, entity });
/** `create-service` on an entity, as a reader says it. */
export function runTitle(data: ReportData, action: string, entity: string): string {
  const said = words(action);
  const title = titleOf(data, entity);
  // A template is often named after its only action, and "create service on create service" says it twice.
  const on = words(title).toLowerCase() === said.toLowerCase() ? "" : " on " + title;
  return said.charAt(0).toUpperCase() + said.slice(1) + on;
}
/** The server names an action and an entity by id. This is how a reader knows them, and what the title says after them. */
export function noticeName(data: ReportData, notice: { title: string; entity: string }): { label: string; rest: string } {
  const [action, rest] = notice.title.split(" on " + notice.entity, 2);
  return rest === undefined ? { label: notice.title, rest: "" } : { label: runTitle(data, action, notice.entity), rest: rest.trim() };
}
/** What a request is about: the first thing its form asks for, which is usually a name. The form puts required fields first, in order. */
export function subjectOf(data: ReportData, action: string, inputs: Record<string, unknown> | undefined): string | undefined {
  const asked = data.actions?.find(one => one.name === action)?.inputs;
  const first = asked?.required?.find(name => asked.properties?.[name]) ?? Object.keys(asked?.properties ?? {})[0];
  const value = first === undefined ? undefined : inputs?.[first];
  return typeof value === "string" && value.trim() && value.length <= 80 ? value.trim() : undefined;
}
/** The names as a list a person would say. A long one ends with how many are left out. */
export function listed(names: string[], limit = 3): string {
  const shown = names.length > limit + 1 ? [...names.slice(0, limit), `${names.length - limit} more`] : names;
  return shown.length < 2 ? shown.join("") : shown.slice(0, -1).join(", ") + " and " + shown.at(-1);
}

/** What waits for this reader in their inbox: approvals until they are given, and bad news until it is read. */
export function fromInbox(data: ReportData, inbox: Notice[], waiting: Waiting[] = [], subjects: Record<string, string> = {}): Attention[] {
  const out: Attention[] = [];
  for (const notice of inbox) {
    if (notice.source.type === "portal" && notice.run) {
      const { label: action, rest } = noticeName(data, notice);
      const label = action + (subjects[notice.run] ? ": " + subjects[notice.run] : "");
      const href = runLink(notice.run, notice.entity);
      if (notice.event === "approval") {
        const by = waiting.find(run => run.id === notice.run)?.requested_by;
        out.push({ key: notice.id, label, href, detail: (by ? titleOf(data, by) : "Somebody") + " asked for this. Nothing happens until it is approved or rejected.", tag: "Approve", tone: "warning" });
      } else if (notice.event === "run-finished" && notice.state !== "succeeded" && !notice.read) {
        out.push({ key: notice.id, label, href, detail: [rest && "Your request " + rest + ".", notice.body].filter(Boolean).join(" "), tag: "Your request", tone: "danger" });
      }
    } else if (notice.source.type === "connector" && !notice.read && !notice.muted && ["critical", "high"].includes(notice.severity ?? "")) {
      out.push({ key: notice.id, label: notice.title, href: "#notifications", detail: `Sent by ${notice.source.name} about ${titleOf(data, notice.entity)}.`,
        tag: notice.severity === "critical" ? "Critical" : "High", tone: notice.severity === "critical" ? "danger" : "warning" });
    }
  }
  // Somebody else is stuck until an approval is given, so those come first.
  return out.sort((a, b) => Number(b.tag === "Approve") - Number(a.tag === "Approve"));
}

/** One line for every rule that fails: the table of the reader's teams names each of them. */
export function fromStandards(data: ReportData, owned: { id: string; failing: string[] }[]): Attention[] {
  const failing = owned.filter(entity => entity.failing.length);
  if (!failing.length) return [];
  return [{ key: "standards", href: "#scorecards", tag: "Standards", tone: "warning",
    label: `${failing.length} of ${owned.length} ${owned.length === 1 ? "entity" : "entities"} your teams own by name ${failing.length === 1 ? "fails" : "fail"} a rule`,
    detail: "The table below names the rules." }];
}

export const lifecycleOf = (data: ReportData, id: string) => {
  const value = fieldsOf(data, id).lifecycle;
  return typeof value === "string" && value ? value : undefined;
};
const leaving = (lifecycle: string | undefined) => lifecycleTone(lifecycle) === "warning";

/** The fields by which the packages say that one thing cannot work without another. */
const USES = ["dependsOn", "consumesApi"];
function uses(data: ReportData, id: string): string[] {
  const fields = data.entities?.[id]?.fields ?? {};
  return [...new Set(USES.flatMap(name => fields[name] ?? []).filter((target): target is string => typeof target === "string"))];
}

/** What the catalog itself shows to be wrong, or about to be, with the things a reader's teams own. */
export function fromCatalog(data: ReportData, owned: string[]): Attention[] {
  const mine = new Set(owned);
  const users = new Map<string, string[]>();
  for (const id of Object.values(data.catalog).flat()) {
    for (const target of uses(data, id)) users.set(target, [...users.get(target) ?? [], id]);
  }
  const broken: Attention[] = [], used: Attention[] = [], unused: Attention[] = [];
  for (const id of owned) {
    const entry = { label: titleOf(data, id), href: entityHref(id) };
    const missing = missingReferences(data, id);
    if (missing.length) {
      broken.push({ ...entry, key: "missing " + id, tag: "Not in the catalog", tone: "danger",
        detail: "It names what is not in the catalog you can see: " + missing.map(item => item.label.toLowerCase() + " " + item.id).join(", ") + "." });
    }
    // Its owner is told once, on the deprecated thing itself.
    const old = uses(data, id).filter(target => !mine.has(target) && leaving(lifecycleOf(data, target)));
    if (old.length) {
      used.push({ ...entry, key: "uses " + id, tag: "Uses deprecated", tone: "warning",
        detail: `It uses ${listed(old.map(target => titleOf(data, target)))}, which ${old.length === 1 ? "is" : "are"} on the way out.` });
    }
    const lifecycle = lifecycleOf(data, id);
    if (!leaving(lifecycle)) continue;
    const by = users.get(id) ?? [];
    const item = { ...entry, key: "leaving " + id, tag: words(lifecycle!).replace(/^./, letter => letter.toUpperCase()) };
    if (by.length) used.push({ ...item, tone: "warning", detail: `Still used by ${listed(by.map(user => titleOf(data, user)))}.` });
    else unused.push({ ...item, tone: "warning", detail: "Nothing you can see in the catalog uses it." });
  }
  return [...broken, ...used, ...unused];
}

/** What was checked about a team's things and found in order, for a reader who also wants the good news. */
export function inOrder(data: ReportData, owned: { id: string; failing: string[]; levels: Record<string, unknown> }[]): string[] {
  const found = fromCatalog(data, owned.map(entity => entity.id));
  const has = (key: string) => found.some(item => item.key.startsWith(key));
  const out: string[] = [];
  if (!owned.length) return out;
  if (!has("missing ")) out.push("everything your teams refer to is in the catalog");
  if (owned.some(entity => uses(data, entity.id).length) && !has("uses ")) out.push("nothing they depend on is deprecated");
  if (owned.some(entity => Object.keys(entity.levels).length) && !owned.some(entity => entity.failing.length)) out.push("every rule passes");
  return out;
}

/** How many of a set are in each lifecycle, the usual one first: "14 production, 1 deprecated, 5 without a lifecycle". */
export function lifecycleSummary(data: ReportData, ids: string[]): string {
  const counts = new Map<string, number>();
  for (const id of ids) {
    const value = lifecycleOf(data, id);
    if (value) counts.set(value, (counts.get(value) ?? 0) + 1);
  }
  if (!counts.size) return "";
  const said = [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([value, count]) => count + " " + words(value).toLowerCase());
  const without = ids.length - [...counts.values()].reduce((sum, count) => sum + count, 0);
  return [...said, ...(without ? [without + " without a lifecycle"] : [])].join(", ");
}
