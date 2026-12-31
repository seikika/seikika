import { h, provide } from "vue";
import { expect, userEvent, within } from "storybook/test";
import PortalApp from "../../ui/src/components/PortalApp.vue";
import PortalLiveView from "../../ui/src/components/PortalLiveView.vue";
import type { PortalApi } from "../../ui/src/api";
import { portalApi } from "../../ui/src/requests";
import assessments from "../fixtures/s4s-assessments.json";
import type { ReportData } from "../src/types";
import "../../ui/src/app.css";

export default { title: "Hosted portal" };

const id = "service:checkout";
const fields = {
  title: "Checkout",
  description: "Processes payments for the storefront.",
  ownership: { owner: "group:payments", status: "verified" },
  grafanaUrl: "https://example.com/d/checkout",
  runbookUrl: "https://example.com/runbooks/checkout",
};
const entity = { id, kind: "Service", fields };
/** Found by its path, as documents and files are: nothing in the id lets a line break. */
const longId = { id: "doc:docs/decisions/01M8CK6XW8PR5AXSA1FQEZ5YD8PROVISIONALLEDGER.md", kind: "Document", fields: { title: "Keep a provisional ledger" } };
const snapshot = "demo-1";
const report: ReportData = {
  portal: "Acme portal",
  viewer: "user:alex",
  snapshot,
  catalog: { Group: ["group:payments"], Service: [id] },
  entityOverview: { [id]: fields },
  entities: { [id]: { fields, provenance: { title: "git:catalog", grafanaUrl: "git:catalog" } } },
  scorecards: {     readiness: {
    title: "Production readiness", kind: "Service", levels: ["silver"],
    rules: { runbook: { title: "Runbook", level: "silver", check: "has(entity.runbookUrl)", basis: "measured" } },
  } },
  scores: { readiness: { [id]: { level: "silver", rules: { runbook: "pass" } } } },
  campaigns: { production: { title: "Production readiness", percent: 50, targetPercent: 80, meeting: 1,
    inScope: 2, includes: [{ scorecard: "readiness", atLeast: "silver" }], entities: { [id]: { meeting: true } } } },
};

const auditRequest = { method: "POST", route: "/v1/actions/{name}/runs", via: "api", address: "192.0.2.10", trace_id: "4bf92f3577b34da6a3ce929d0e0e4736" };
const auditEvents = [
  { seq: 7, id: "7", at: "2026-11-25T12:00:07.120Z", event: "run.finish", outcome: "failed", count: 1, target: "run_1", actor: { user: "user:alex", method: "portal" }, detail: { action: "restart", entity: id, state: "failed" } },
  { seq: 6, id: "6", at: "2026-11-25T12:00:06.120Z", event: "action.run", outcome: "success", count: 1, target: id, actor: { user: "user:alex", subject: "alex@example.com", method: "session" }, request: auditRequest, detail: { action: "restart", run: "run_1", state: "approved" } },
  { seq: 5, id: "5", at: "2026-11-25T12:00:05.120Z", event: "access.change", outcome: "success", count: 1, detail: { granted: ["user:alex member group:platform"] } },
  { seq: 4, id: "4", at: "2026-11-25T12:00:04.120Z", event: "read", outcome: "refused", reason: "hidden", count: 1, target: "service:ledger", actor: { user: "user:sam", method: "session" }, request: { ...auditRequest, method: "GET", route: "/v1/entities/{id}" } },
  { seq: 3, id: "3", at: "2026-11-25T12:00:03.120Z", last_at: "2026-11-25T12:00:09.000Z", event: "read", outcome: "refused", reason: "invalid-credentials", count: 1204, actor: { method: "pat", credential: "3f1c0a9b2d4e" }, request: { ...auditRequest, method: "GET", route: "/v1/entities" } },
  { seq: 2, id: "2", at: "2026-11-25T12:00:02.120Z", event: "token.create", outcome: "success", count: 1, target: "token:3f1c0a9b2d4e", actor: { subject: "seikika", method: "database" }, detail: { subject: "alex", scope: "read", account: "ops" } },
  { seq: 1, id: "1", at: "2026-11-25T12:00:01.120Z", event: "sign-in", outcome: "success", count: 1, actor: { user: "user:alex", subject: "alex@example.com", method: "session" }, request: { ...auditRequest, method: "GET", route: "/auth/callback" } },
];
function auditPage(query: URLSearchParams) {
  const wanted = (event: (typeof auditEvents)[number]) => (!query.get("event") || event.event === query.get("event"))
    && (!query.get("outcome") || event.outcome === query.get("outcome")) && (!query.get("actor") || event.actor?.user === query.get("actor"));
  const before = Number(query.get("before") ?? Infinity);
  const found = auditEvents.filter(event => wanted(event) && event.seq < before);
  return { events: found.slice(0, 5), next: found.length > 5 ? found[4].seq : null };
}

const historyDays = Array.from({ length: 10 }, (_, i) => "2026-11-" + (15 + i));

function story(route: string, data: unknown = report, status = 200, options: { /** The portal keeps results by day. */ history?: boolean; previewFails?: boolean; neverAnswers?: boolean; /** Sources that were not read yet. */ reading?: number; opsForbidden?: boolean; opsUnavailable?: boolean; connectorFailed?: boolean; opsUnauthenticated?: boolean; reportConnectionLost?: boolean; dispatchUncertain?: boolean; detailUnavailable?: boolean; ownershipRestricted?: boolean; detailSnapshotMismatch?: boolean; inbox?: unknown[]; /** How many times the inbox fails before it answers. */ inboxUnavailable?: number; announces?: boolean; panels?: Record<string, Record<string, unknown>>; panelsUnavailable?: boolean; owned?: { id: string; levels: Record<string, string>; failing: string[] }[] } = {}) {
  const makeRequest = (): PortalApi => {
    let opsAttempts = 0;
    let reportAttempts = 0;
    let banner: unknown = options.announces ? { id: "ntf_9", revision: 1, title: "Payments moves to the new cluster on Sunday", body: "Expect two short interruptions between 08:00 and 09:00 UTC.", link: "https://status.example.com/payments" } : null;
    let panelReads = 0;
    /** Each list of the inbox fails on its own. */
    const inboxReads: Record<string, number> = {};
    let decided: Record<string, unknown> | undefined;
    let withdrawn: Record<string, unknown> | undefined;
    let dispatchAttempts = 0;
    let detailAttempts = 0;
    let inbox = (options.inbox ?? []) as { id: string; read: boolean }[];
    let muted = ["deploys"];
    let email = true;
    return async (path, init) => {
      const { operationName, variables } = path === "/v1/graphql" ? JSON.parse(String(init?.body)) : {};
      const root = new Map([
        ["PortalStatus", "portalStatus"], ["PortalUnread", "unread"], ["PortalHome", "home"], ["PortalOperations", "operations"],
        ["EntityTools", "entity"], ["Ownership", "explain"], ["Radar", "entities"], ["Search", "entities"],
        ["CampaignHistory", "campaignHistory"], ["ScorecardHistory", "scorecardHistory"], ["EntityHistory", "entityHistory"],
      ]).get(operationName);
      const json = (body: unknown, status = 200, at = snapshot) => ({
        status, body: root && status === 200 ? { data: { [root]: body } } : body, snapshot: at,
      });
      if (operationName === "PortalStatus") return json({ snapshot, admin: !options.opsForbidden, audit: !options.opsForbidden, reading: options.reading ?? 0 });
      const url = new URL(path, "https://portal.example.com");
      if (url.pathname === "/v1/views/report") {
        if (options.neverAnswers) return new Promise(() => {});
        if (options.reportConnectionLost && reportAttempts++ === 0) throw new Error("Connection lost");
        return json(data, status);
      }
      if (operationName?.endsWith("History") && !options.history) return json({ title: "Not found" }, 404);
      if (operationName === "ScorecardHistory") return json({ levels: ["none", "silver"], days: historyDays.map((day, i) => ({ day, inScope: 12, levels: { none: 12 - i, silver: i } })) });
      if (operationName === "CampaignHistory") return json({ targetPercent: 80, days: historyDays.map((day, i) => ({ day, inScope: 12, meeting: i })) });
      if (operationName === "EntityHistory") return json({ entity: id, changes: [
        { day: "2026-11-24", scorecard: "readiness", from: "none", to: "silver", rules: [{ rule: "runbook", from: "fail", to: "pass" }] },
        { day: "2026-11-20", scorecard: "readiness", from: "silver", to: "none", rules: [] },
      ] });
      if (operationName === "Radar") return json({
        items: technologies.map(fields => ({ id: "technology:" + fields.title.toLowerCase(), fields })),
      });
      if (operationName === "Search") return json({ items: variables.q === "missing" ? [] : [entity, ...variables.q === "ledger" ? [longId] : []] });
      if (operationName === "PortalHome" || url.pathname === "/v1/views/home") {
        if (url.searchParams.has("public_catalog")) {
          const report = data as ReportData | null;
          return report?.publicCatalog || report?.viewerMethod === "guest" ? json(data) : json(null, 204);
        }
        return json({ teams: ["group:payments"], read_at: "2026-11-25T12:00:00Z", owned: options.owned ?? [{ id, levels: { readiness: "silver" }, failing: [] }] });
      }
      if (operationName === "PortalOperations" && options.opsUnauthenticated) return json({ title: "Authentication required" }, 401);
      if (operationName === "PortalOperations" && options.opsForbidden) return json({ title: "Access denied", detail: "Operations is available to portal administrators." }, 403);
      if (operationName === "PortalOperations" && options.opsUnavailable && opsAttempts++ === 0) return json({ title: "Operations unavailable", detail: "Try loading operations again." }, 503);
      if (operationName === "PortalOperations" && options.connectorFailed) return json({
        snapshot, input_version: 3, recompute_ms: 12,
        connectors: [{ name: "git", runtime: "in-image", registered: null, last_read: { service: null, team: null },
          failed_reads: Object.fromEntries(["service", "team"].map(kind => [kind, { failures: 3, status: "failed", at: "2026-11-25T12:00:00Z", retry_after: null,
            error: { code: "source", message: "cannot run git: No such file or directory (os error 2)" } }])) },
          { name: "advisories", runtime: "in-image", registered: "2026-11-25T12:00:00Z", last_read: { advisory: "2026-11-25T12:00:00Z" }, warnings: [{ message: "job advisories: cannot run osv-scanner; skipped (optional)", at: "2026-11-25T12:00:00Z" }] },
          { name: "hr", runtime: "in-image", registered: "2026-11-25T12:00:00Z", last_read: { team: "2026-11-25T12:00:00Z" }, held_removals: { team: { missing: 38, existing: 40, reason: "a resync may not remove 90% or more of a kind's records", at: "2026-11-25T12:00:00Z" } } }],
        pending_commands: [], unverified_ownership: [], orphans: ["workflow:dynamic/dependabot/dependabot-security-updates", ...Array.from({ length: 2632 }, (_, index) => `review-file:docs/${index}.md`)],
        diagnostics: [{ code: "connector-unavailable", location: "git", message: "The connector could not be reached." }],
      });
      if (operationName === "PortalOperations") return json({
        snapshot, input_version: 3, recompute_ms: 12,
        connectors: [{ name: "git", runtime: "in-image", registered: "2026-11-25T12:00:00Z", last_read: { service: "2026-11-25T12:00:00Z" } }],
        notifications: [
          { channel: "email", waiting: 1, sent: 42, skipped: 7, failed: 0, unknown: 0, problem: null },
          { channel: "webhook:chat", waiting: 0, sent: 12, skipped: 0, failed: 2, unknown: 1, problem: "the receiver answered 404" },
          { channel: "webhook:pager", off: true, problem: "its url could not be resolved" },
        ],
        pending_commands: [], unverified_ownership: [], orphans: [], diagnostics: [],
      });
      if (url.pathname.endsWith("/panels") && options.panelsUnavailable && panelReads++ === 0) return json({ detail: "Unavailable" }, 503);
      if (url.pathname.endsWith("/panels") && options.panels) return json({
        items: Object.entries(options.panels).map(([name, { title, live }]) => ({ name, title, live, team: false })),
      });
      const panel = options.panels?.[url.pathname.split("/panels/")[1]];
      if (panel) return json(url.searchParams.get("fresh") === "true" && panel.live ? { ...panel, sources: [read()] } : panel);
      if (operationName === "EntityTools" && options.detailUnavailable && detailAttempts++ === 0) return json({ detail: "Unavailable" }, 503);
      if (operationName === "EntityTools") return json({
        actions: [{ name: "refresh-slo", description: "Read the latest SLO data", allowed: true }],
        freshness: [{ connector: "git", kind: "service", last_read: "2026-11-25", problem: null }],
        refreshable: true, assigned: variables.id === id, restricted: {},
      }, 200, options.detailSnapshotMismatch ? "demo-2" : snapshot);
      if (init?.method === "POST" && url.pathname.endsWith("/refresh")) return json({ commands: ["demo"] }, 202);
      if (url.pathname.startsWith("/v1/commands/")) return json({ status: "succeeded", snapshot });
      if (operationName === "Ownership" && options.ownershipRestricted) return json({ detail: "Restricted" }, 403);
      if (operationName === "Ownership") return json({ authority: { status: "verified", explanation: "The ownership claim matches the repository." } });
      if (url.pathname === "/v1/actions/request-review/previews" && options.previewFails) return json({ detail: "The preview service is unavailable. Try again." }, 503);
      if (url.pathname === "/v1/actions/request-review/previews") return json({
        effects: ["A review request will be sent to the payments team."],
        approval: { required: true, approvers: ["group:payments"] }, executor_preview: true, confirm_token: "demo-token",
      });
      if (url.pathname === "/v1/actions/request-review/runs") {
        if (options.dispatchUncertain && dispatchAttempts++ > 0) return json({ detail: "The service did not confirm the request." }, 503);
        return json({ id: "run:demo", state: "awaiting_approval", pending_approvers: ["group:payments"] }, 202);
      }
      if (url.pathname === "/v1/actions/create-service/previews") {
        const { inputs } = JSON.parse(String(init?.body)) as { inputs: { name: string; provider: string } };
        return json({ effects: [`Create the repository acme/${inputs.name}.`, `Prepare its environment on ${inputs.provider}.`],
          approval: { required: false }, executor_preview: true, confirm_token: "demo-token" });
      }
      if (url.pathname === "/v1/actions/create-service/runs") return json({ id: "run:created", state: "running" }, 202);
      if (url.pathname === "/v1/runs/run%3Acreated") return json(createdRun);
      if (url.pathname === "/v1/runs/run%3Ademo/approvals") {
        const { decision, note } = JSON.parse(String(init?.body));
        const event = { at: "2026-11-25T12:10:00Z", state: decision === "approve" ? "approved" : "rejected", by: "user:alex", note };
        decided = { state: event.state, can_review: false, pending_approvers: [], events: [...reviewRun.events, event] };
        return json({ ...reviewRun, ...decided });
      }
      if (url.pathname === "/v1/runs/run%3Adelegated/cancel") {
        withdrawn = { state: "cancelled", can_cancel: false, events: [...delegatedRun.events, { at: "2026-11-25T12:10:00Z", state: "cancelled", by: "user:alex" }] };
        return json({ ...delegatedRun, ...withdrawn });
      }
      if (url.pathname === "/v1/runs/run%3Ademo") return json({ ...reviewRun, ...decided });
      if (url.pathname === "/v1/runs/run%3Aproposal") return json(proposedRun);
      if (url.pathname === "/v1/runs/run%3Adelegated") return json({ ...delegatedRun, ...withdrawn });
      if (url.pathname === "/v1/runs/run%3Averified") return json(verifiedRun);
      if (url.pathname === "/v1/runs") return json({
        runs: [reviewRun, verifiedRun, ...stoppedRuns].filter(run => [null, run.state].includes(url.searchParams.get("state"))),
      });
      const stopped = stoppedRuns.find(run => url.pathname === "/v1/runs/" + encodeURIComponent(run.id));
      if (stopped) return json(stopped);
      if (url.pathname === "/v1/rebellion" && init?.method === "POST") return json({ detail: "This review example cannot record decisions." }, 403);
      if (url.pathname === "/v1/rebellion") return json({
        assignments: [{ binding: { id: "review-safety", scope: id, standard: "readiness", rule: "runbook",
          issuer: "group:platform", revision: "demo-1" }, actions: ["challenge"] }], cases: [],
      });
      if (operationName === "PortalUnread") return json({ unread: inbox.filter((n) => !n.read).length, more: false, announcement: banner, announces: options.announces === true });
      if (url.pathname === "/v1/announcements") return json({}, 201);
      if (url.pathname === "/v1/notifications/read") {
        const body = JSON.parse(String(init?.body));
        if (body.notifications?.some((seen: { id: string }) => seen.id === "ntf_9")) banner = null;
        inbox = inbox.map((n) => body.through || body.notifications.some((seen: { id: string }) => seen.id === n.id)
          ? { ...n, read: body.read ?? true } : n);
        return json(null, 204);
      }
      if (url.pathname === "/v1/notifications" && (inboxReads[url.search] = (inboxReads[url.search] ?? 0) + 1) <= (options.inboxUnavailable ?? 0)) return json({ title: "Notifications unavailable", detail: "The inbox is unavailable; try again." }, 502);
      if (url.pathname === "/v1/notifications") return json({
        notifications: inbox.filter((n) => url.searchParams.get("unread") !== "true" || !n.read), next: null,
      });
      if (url.pathname === "/v1/notifications/settings") {
        const body = JSON.parse(String(init?.body ?? "{}"));
        muted = [...new Set([...muted, ...body.mute ?? []])].filter((name) => !body.unmute?.includes(name));
        email = body.email ?? email;
        return json({ muted, email });
      }
      if (url.pathname === "/v1/search") return json({ items: !/checkout|runbook/i.test(url.searchParams.get("q") ?? "") ? [] : [
        { type: "page", entity: id, entityTitle: "Checkout", path: "runbook.md", pageTitle: "Checkout runbook", title: "Checkout runbook", excerpt: [{ text: "What to do when payments stop." }] },
      ] });
      if (url.pathname === "/v1/docs") return json({ items: [
        { entity: "service:billing", title: "billing", kind: "Service", documents: 1, first: "README.md" },
        { entity: id, title: "Checkout", kind: "Service", documents: 2, first: "openapi.yaml" },
        { entity: "repo:acme/handbook", title: "acme/handbook", kind: "Repository", documents: 480, first: "README.md" },
      ] });
      if (url.pathname === docsBase) return json({ items: [{ path: "openapi.yaml", title: "Refunds API", section: [], format: "openapi" }, { path: "runbook.md", title: "Checkout runbook", section: [], format: "markdown" }] });
      if (url.pathname === docsBase + "/runbook.md") return json(runbook);
      if (url.pathname === docsBase + "/openapi.yaml") return json({ title: "Refunds API", operation: refundOperation });
      if (url.pathname === "/v1/audit") return json(auditPage(url.searchParams));
      return json(null, 404);
    };
  };
  return {
    render: () => ({
      setup() {
        provide(portalApi, makeRequest());
        return () => h(PortalApp, { initialRoute: route });
      },
    }),
  };
}

const docsBase = "/v1/entities/" + encodeURIComponent(id) + "/docs";
const refundOperation = {
  method: "POST", path: "/payments/{id}/refunds", summary: "Refund a payment", deprecated: false, security: ["bearer"], description: [],
  parameters: [{ name: "id", in: "path", required: true, schema: { type: "string", format: "uuid" } }],
  requestBody: { required: true, content: [{ type: "application/json", schema: { name: "Refund", type: "object", properties: [
    { name: "amount", required: true, schema: { type: "integer", minimum: "1", example: "1250" } },
    { name: "reason", required: false, schema: { type: "string", enum: ["duplicate", "requested"] } },
    { name: "id", required: false, schema: { type: "string", readOnly: true } },
  ] } }] },
  responses: [
    { status: "201", description: [], content: [{ type: "application/json", schema: { type: "object", properties: [] }, example: "{\n  \"id\": \"re_1\"\n}" }] },
    { status: "404", description: [], content: [] },
  ],
};
const words = (text: string) => [{ type: "text", text }];
const heading = (level: number, id: string, text: string) => ({ type: "heading", level, id, children: words(text) });
const row = (type: string, ...cells: string[]) => ({ type, children: cells.map(cell => ({ type: "tableCell", children: words(cell) })) });
const runbook = {
  title: "Checkout runbook",
  contents: [{ level: 2, id: "restart", title: "Restart the service" }, { level: 2, id: "alerts", title: "Alerts" }, { level: 2, id: "contact", title: "Contact" }],
  body: [
    heading(1, "checkout-runbook", "Checkout runbook"),
    { type: "paragraph", children: words("What to do when payments stop.") },
    { type: "admonition", kind: "warning", children: [{ type: "paragraph", children: words("Tell the payments team before you restart during the day.") }] },
    heading(2, "restart", "Restart the service"),
    { type: "codeBlock", language: "sh", text: "kubectl rollout restart deployment/checkout" },
    heading(2, "alerts", "Alerts"),
    { type: "table", align: [], children: [row("tableHead", "Alert", "First step"), row("tableRow", "Slow refunds", "Check the queue"), row("tableRow", "No payments", "Restart the service")] },
    heading(2, "contact", "Contact"),
    { type: "paragraph", children: words("Ask in the payments channel.") },
  ],
};
const entityRoute = "entity/" + encodeURIComponent(id);
export const Home = story("overview");
const read = (more = {}) => ({ connector: "ci", key: "acme/checkout", state: "read", read_at: "2026-11-25T12:00:00Z", stale: false, ...more });
const panel = (title: string, more = {}) => ({ title, live: false, team: false, empty: null, links: [], sources: [read()], items: [], total: 0, ...more });
const builds = ["Release 214", "Release 213", "Release 212", "Release 211"].map((title, at) => ({
  key: "acme/checkout", title, url: "https://ci.example.com/checkout/" + (214 - at), status: at === 1 ? "Failed" : "Passed", tone: at === 1 ? "danger" : "success",
  at: "2026-11-25T1" + (1 - Math.min(at, 1)) + ":0" + at + ":00Z", detail: null, facts: [{ label: "Duration", value: 4 + at + " min" }],
}));
const toolPanels = {
  builds: panel("Builds", { live: true, items: builds, total: 12, links: [{ key: "acme/checkout", url: "https://ci.example.com/checkout" }] }),
  incidents: panel("Incidents", { empty: "No open incidents" }),
  quality: panel("Code quality", { sources: [read({ connector: "quality", stale: true, read_at: "2026-11-20T12:00:00Z" })],
    items: [{ key: "acme/checkout", title: "Quality gate", url: null, status: "Passed", tone: "success", at: null, detail: null, facts: [{ label: "Coverage", value: "81%" }] }], total: 1 }),
  alerts: panel("Security alerts", { items: { redacted: true } }),
  errors: panel("Errors", { live: true, sources: [read({ connector: "errors", state: "failed", problem: "The tool refused the portal's token", read_at: null })] }),
};
export const EntityToolPanels = story(entityRoute, report, 200, { panels: toolPanels });
export const EntityToolPanelsUnavailable = story(entityRoute, report, 200, { panels: toolPanels, panelsUnavailable: true });
const technologies = [
  { title: "Rust", ring: "Adopt", quadrant: "Languages", ringOrder: 0, quadrantOrder: 0, moved: "stayed", description: "Use it for services that must stay fast under load." },
  { title: "Perl", ring: "Hold", quadrant: "Languages", ringOrder: 2, quadrantOrder: 0, moved: "out", description: "Do not start new work with it." },
  { title: "Postgres", ring: "Adopt", quadrant: "Data", ringOrder: 0, quadrantOrder: 1, moved: "stayed", description: "The default database." },
  { title: "DuckDB", ring: "Trial", quadrant: "Data", ringOrder: 1, quadrantOrder: 1, moved: "in", description: "Try it for reports on one machine." },
];
export const TechRadar = story("tech-radar", {
  ...report, catalog: { ...report.catalog, Technology: technologies.map(({ title }) => "technology:" + title.toLowerCase()) },
  entities: { ...report.entities, ...Object.fromEntries(technologies.map(fields => ["technology:" + fields.title.toLowerCase(), { fields, provenance: {} }])) },
  kinds: { ...report.kinds, Technology: { fields: { ringOrder: { type: "integer" }, quadrantOrder: { type: "integer" } } } },
});
const refunds = "service:refunds";
const ledger = "service:ledger";
const teamReport: ReportData = {
  ...report,
  catalog: { Group: ["group:payments"], Service: [id, refunds, ledger] },
  scorecards: {
    ...report.scorecards,
    readiness: { ...report.scorecards.readiness, levels: ["bronze", "silver", "gold"] },
    recovery: {
      title: "Recovery", kind: "Service", levels: ["bronze", "silver", "gold"],
      rules: { backup: { title: "Backup", level: "bronze", check: "true", basis: "measured" } },
    },
  },
  scores: {
    readiness: {
      [id]: { level: "silver", rules: { runbook: "pass" } },
      [refunds]: { level: "none", rules: { runbook: "fail" } },
      [ledger]: { level: "gold", rules: { runbook: "pass" } },
    },
    recovery: {
      [id]: { level: "none", rules: { backup: "fail" } },
      [refunds]: { level: "bronze", rules: { backup: "pass" } },
      [ledger]: { level: "gold", rules: { backup: "pass" } },
    },
  },
};
export const OwnedEntities = story("overview", teamReport, 200, {
  owned: [
    { id, levels: { readiness: "silver", recovery: "none" }, failing: ["recovery:backup"] },
    { id: refunds, levels: { readiness: "none", recovery: "bronze" }, failing: ["readiness:runbook"] },
    { id: ledger, levels: { readiness: "gold", recovery: "gold" }, failing: [] },
  ],
});
const plainFields = { title: "Importer", description: "Reads old orders.", owner: "group:gone", lifecycle: "deprecated", dependsOn: ["resource:mainframe"] };
const plainReport: ReportData = {
  portal: "Acme portal", viewer: "user:alex", snapshot, scorecards: {}, scores: {},
  catalog: { Group: ["group:payments"], Component: ["component:importer", "component:ledger"], Resource: ["resource:orders"] },
  kinds: { Component: {
    fields: { owner: { type: "string" }, lifecycle: { type: "string" }, dependsOn: { type: "list" } },
    relations: { dependsOn: { many: true } }, display: { facts: ["owner", "lifecycle"], relations: { dependsOn: "Depends on" } },
  } },
  entities: {
    "component:importer": { fields: plainFields },
    "component:ledger": { fields: { title: "Ledger", owner: "group:payments", lifecycle: "production", dependsOn: ["resource:orders"] } },
  },
  views: {
    "component:importer": { owner: { owner: "group:gone", source: "owner" } },
    "component:ledger": { owner: { owner: "group:payments", source: "owner" } },
  },
} as unknown as ReportData;
/** A portal with no scorecards opens on the reader's own entities, with no verdict to explain away. */
export const HomeWithoutScorecards = story("overview", plainReport, 200, {
  owned: [{ id: "component:importer", levels: {}, failing: [] }, { id: "component:ledger", levels: {}, failing: [] }],
});
/** Without the importer, whose owner and dependency are not in the catalog. */
const soundReport: ReportData = { ...plainReport,
  entities: { "component:ledger": plainReport.entities!["component:ledger"] }, catalog: { ...plainReport.catalog, Component: ["component:ledger"] } };
/** A reader with nothing to do is told what was checked. */
export const HomeInGoodOrder = {
  ...story("overview", soundReport, 200, { owned: [{ id: "component:ledger", levels: {}, failing: [] }] }),
  play: async ({ canvasElement }) => {
    await within(canvasElement).findByText("Nothing right now.");
  },
};
/** The inbox cannot be read, which must not look like an empty one. */
export const HomeWithoutInbox = {
  ...story("overview", plainReport, 200, { owned: [{ id: "component:ledger", levels: {}, failing: [] }], inboxUnavailable: 1 }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByText(/could not be read/);
    if (canvas.queryByText("Nothing right now.")) throw new Error("an unread inbox looks empty");
  },
};
/** Its owner and a dependency are not in the catalog, and the page says so. */
export const EntityWithMissingReferences = story("entity/" + encodeURIComponent("component:importer"), plainReport);
export const ComponentCards = story("catalog/Component?view=cards", plainReport);
export const ComponentList = story("catalog/Component?view=grid", plainReport);
export const Catalog = story("catalog/Service");
export const Search = story("search?q=checkout");
export const SearchLongNames = story("search?q=ledger");
export const SearchEmpty = story("search?q=missing");
export const Entity = story(entityRoute);
export const EntityDetailsDifferentSnapshot = story(entityRoute, report, 200, { detailSnapshotMismatch: true });
export const EntityDetailsUnavailable = story(entityRoute, report, 200, { detailUnavailable: true });
export const EntityOwnershipRestricted = story(entityRoute, report, 200, { ownershipRestricted: true });
export const EntityWithoutScore = story(entityRoute, { ...report, scores: {} });
export const EntityRestricted = story(entityRoute, {
  ...report,
  entities: { [id]: { fields: { ...fields, contact: { redacted: true, visible_to: "the payments team", requires: "can_view_details" } } } },
  scores: { readiness: { [id]: { level: "silver" } } },
});
export const Scorecard = story("scorecard/readiness");
const cardId = "scorecard:acme/readiness";
export const MetaScorecard = story("catalog/Scorecard", {
  ...report,
  portalName: "acme",
  catalog: { ...report.catalog, Scorecard: [cardId] },
  entities: { ...report.entities, [cardId]: { fields: { name: "readiness" } } },
});
export const Campaign = story("campaign/production");
export const Operations = story("operations");
export const AuditLog = story("audit-log");
export const AuditLogNothingFound = story("audit-log?actor=user%3Anobody");
const inbox = [
  { id: "ntf_3", revision: 3, entity: id, at: "2026-11-25T12:00:00Z", read: false, source: { type: "portal" }, severity: "high",
    title: "request-review on service:checkout needs your approval", event: "approval", run: "run:demo" },
  { id: "ntf_2", revision: 2, entity: id, at: "2026-11-25T11:30:00Z", read: false, source: { type: "connector", name: "pager" }, severity: "critical",
    title: "Checkout is failing one request in five", body: "Payments time out in one region.\nThe on-call engineer has been paged.",
    link: "https://status.example.com/incidents/42" },
  { id: "ntf_1", revision: 1, entity: id, at: "2026-11-24T09:00:00Z", read: true, source: { type: "portal" }, severity: "normal",
    title: "request-review on service:checkout succeeded", event: "run-finished", state: "succeeded", run: "run:verified" },
];
/** Approvals and incidents lead the page, and the catalog's own problems follow. */
export const HomeNeedsAttention = story("overview", plainReport, 200, {
  inbox, owned: [{ id: "component:importer", levels: {}, failing: [] }, { id: "component:ledger", levels: {}, failing: [] }],
});
/** The handbook leads, although its kind and its name sort last. */
export const DocumentationList = {
  ...story("docs"),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByRole("link", { name: "acme/handbook" });
    const links = canvas.getAllByRole("link").map(link => link.textContent).filter(name => /handbook|Checkout|billing/.test(name ?? ""));
    expect(links).toEqual(["acme/handbook", "Checkout", "billing"]);
  },
};
export const DocumentationPage = story("docs?entity=" + encodeURIComponent(id) + "&page=runbook.md", {
  ...report, views: { [id]: { owner: { owner: "group:payments", source: "ownership" } } },
});
export const ApiOperation = {
  ...story("docs?" + new URLSearchParams({ entity: id, page: "openapi.yaml", focus: "POST /payments/{id}/refunds" })),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByRole("button", { name: "Copy example request" });
    canvas.getByText(/"amount": 1250/);
    canvas.getByText("Made from the schema, so the values are placeholders.");
    canvas.getByText(/"id": "re_1"/);
  },
};
export const Notifications = story("notifications", report, 200, { inbox });
export const NotificationsAll = story("notifications?view=all", report, 200, { inbox });
export const NotificationsSettings = story("notifications?view=settings", report, 200, { inbox });
export const AnnouncementBanner = story("overview", plainReport, 200, { announces: true });
export const AnnouncementForm = story("notifications?view=announce", report, 200, { inbox, announces: true });
export const NotificationsEmpty = story("notifications");
export const NotificationsUnavailable = story("notifications", report, 200, { inbox, inboxUnavailable: 2 });
// The fixture is local: preview and dispatch demonstrate the UI without starting a real run.
const actionReport = {
  ...report,
  actions: [{ name: "request-review", description: "Ask the owning team to review this service.",
    kind: "Service", entities: [id], executor: "command", inputs: {
      properties: { reason: { type: "string", title: "Reason", description: "What should the team review?" } },
      required: ["reason"],
    } }],
};
const reviewRun = {
  id: "run:demo", entity: id, action: "request-review", state: "awaiting_approval", requested_by: "user:sam",
  pending_approvers: ["group:payments"], can_review: true, started: "2026-11-25T12:00:00Z",
  effects: [{ target: "Checkout", destination: "Payments team" }],
  inputs: { reason: "Review the service before launch." },
  events: [{ at: "2026-11-25T12:00:00Z", state: "awaiting_approval" }],
};
const delegatedRun = {
  ...reviewRun, id: "run:delegated", requested_by: "user:alex", can_review: false, can_cancel: true,
  child: { id: "run:child", state: "awaiting_approval" },
  events: [{ at: "2026-11-25T12:00:00Z", state: "dispatched" }, ...reviewRun.events],
};
const proposedRun = {
  ...reviewRun, id: "run:proposal", entity: "portal:payments", state: "dispatched", can_review: false,
  outputs: { workflow_run: "https://forge.example.test/platform/payments/actions/runs/412" },
  child: { id: "run:child-proposal", state: "proposed", outputs: {
    review: { url: "https://forge.example.test/platform/payments/pull/17" },
    workflow_run: "https://forge.example.test/platform/payments/actions/runs/412",
    pipeline: "javascript:void(0)",
  } },
  events: [{ at: "2026-11-25T12:00:00Z", state: "dispatched" }],
};
const verifiedRun = {
  ...reviewRun, id: "run:verified", state: "succeeded", can_review: false, requested_by: "user:alex",
  verification: { held: true, held_before: false, postcondition: "entity.reviewRecorded", snapshot },
  events: [
    { at: "2026-11-25T12:00:00Z", state: "executor_succeeded" },
    { at: "2026-11-25T12:01:00Z", state: "succeeded" },
  ],
};
const stoppedRun = (state: string, by: string, note: string, more = {}) => ({
  ...reviewRun, id: "run:" + state, state, can_review: false, requested_by: "user:alex", ...more,
  events: [...reviewRun.events, { at: "2026-11-25T12:05:00Z", state, by, note }],
});
const stoppedRuns = [
  stoppedRun("rejected", "user:sam", "Finish the runbook first."),
  stoppedRun("cancelled", "user:alex", "Asked for the wrong service."),
  stoppedRun("failed", "system", "", { error: "The review service refused the request: the token has expired." }),
  stoppedRun("timed_out", "system", ""),
  stoppedRun("unverified", "system", "", { verification: { held: false, held_before: false, postcondition: "entity.reviewRecorded", snapshot } }),
];
export const ActionRunRejected = story("actions?run=run%3Arejected", actionReport);
export const ActionRunCancelled = story("actions?run=run%3Acancelled", actionReport);
export const ActionRunFailed = story("actions?run=run%3Afailed", actionReport);
export const ActionRunTimedOut = story("actions?run=run%3Atimed_out", actionReport);
export const ActionRunUnverified = story("actions?run=run%3Aunverified", actionReport);
export const ActionRunHistory = story("actions?view=runs", actionReport);
export const ActionRunForReview = story("actions?run=run%3Ademo", actionReport);
export const ActionRunVerified = story("actions?run=run%3Averified", actionReport);
export const ActionRunProposed = story("actions?run=run%3Aproposal&entity=service%3Acheckout", actionReport);
export const ActionCancelDelegatedRun = {
  ...story("actions?run=run%3Adelegated", actionReport),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: "Cancel run" }));
    await canvas.findByText("Check the target and any external workflow or proposal. It can continue after the portal records cancellation.");
  },
};
export const ActionHome = story("overview", actionReport);
/** @pageId overview.guide */
export const ActionGuide = story("overview?view=guide", actionReport);
export const RequestReview = story("actions", actionReport);
export const ActionPreview = {
  ...RequestReview,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/Reason/), "Review the service before launch.");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    await canvas.findByText("Approval required");
  },
};
export const ActionAwaitingApproval = {
  ...RequestReview,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/Reason/), "Review the service before launch.");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    await canvas.findByText("Approval required");
    await userEvent.click(canvas.getByRole("button", { name: "Submit for approval" }));
    await canvas.findByText("Waiting for payments. Nothing has changed yet.");
  },
};
/** The portal cannot tell whether the request arrived, so it must not invite a second one. */
export const ActionDispatchUncertain = {
  ...story("actions", actionReport, 200, { dispatchUncertain: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const send = async () => {
      await userEvent.type(await canvas.findByLabelText(/Reason/), "Review the service before launch.");
      await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
      await userEvent.click(await canvas.findByRole("button", { name: "Submit for approval" }));
    };
    // The first request arrives, so that its run could be mistaken for the second one's.
    await send();
    await canvas.findByText("Waiting for payments. Nothing has changed yet.");
    await userEvent.click(canvas.getByRole("button", { name: "Request something else" }));
    await send();
    await canvas.findByRole("alert");
  },
};
export const ActionPreviewError = {
  ...story("actions", actionReport, 200, { previewFails: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/Reason/), "Review the service before launch.");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    await canvas.findByRole("alert");
  },
};
/** As a form converted from a Backstage template asks: sections, conditions, labels, lists, a nested object and entities. */
const createReport = {
  ...report,
  catalog: { ...report.catalog, Group: ["group:payments", "group:platform", "group:search"], Template: ["template:service"] },
  entityOverview: { ...report.entityOverview, "group:payments": { title: "Payments" }, "group:platform": { title: "Developer platform" },
    "group:search": { title: "Search and discovery" }, "template:service": { title: "Service template" } },
  actions: [{ name: "create-service", description: "Create a service with its repository, pipeline and first environment.",
    kind: "Template", entities: ["template:service"], executor: "command", inputs: {
      type: "object", required: ["name", "owner", "provider"],
      properties: {
        name: { type: "string", title: "Name", description: "Lower-case letters, digits and hyphens.", pattern: "^[a-z][a-z0-9-]*$", maxLength: 40, "x-seikika-placeholder": "checkout-api" },
        owner: { type: "string", title: "Owner", description: "The team that looks after the service.", "x-seikika-entities": ["Group"], "x-seikika-placeholder": "Start typing a team" },
        description: { type: "string", title: "What it does", "x-seikika-widget": "textarea" },
        repository: { type: "object", title: "Repository", description: "Where the code goes.", required: ["visibility"], properties: {
          visibility: { type: "string", title: "Who can read it", enum: ["internal", "private"], enumNames: ["Everyone at Acme", "Only the owning team"], default: "internal" },
          topic: { type: "string", title: "Topic" } } },
        provider: { type: "string", title: "Cloud", enum: ["aws", "gcp"], enumNames: ["Amazon Web Services", "Google Cloud"], default: "aws" },
        features: { type: "array", title: "Add to the service", items: { type: "string", enum: ["db", "queue", "cache"], enumNames: ["PostgreSQL database", "Message queue", "Cache"] }, default: ["db"] },
        reviewers: { type: "array", title: "Also review changes", items: { type: "string", "x-seikika-entities": ["Group"] } },
      },
      allOf: [
        { if: { properties: { provider: { const: "aws" } }, required: ["provider"] }, then: { required: ["account"], properties: {
          account: { type: "string", title: "AWS account", description: "Its 12 digits.", pattern: "^[0-9]{12}$" },
          region: { type: "string", title: "Region", enum: ["us-east-1", "eu-west-1"], enumNames: ["US East (Virginia)", "Europe (Ireland)"], default: "eu-west-1" } } },
        else: { required: ["project"], properties: {
          project: { type: "string", title: "Google Cloud project" },
          region: { type: "string", title: "Region", enum: ["us-central1", "europe-west1"], enumNames: ["US (Iowa)", "Europe (Belgium)"], default: "europe-west1" } } } },
        { if: { properties: { provider: { const: "aws" }, region: { const: "us-east-1" } }, required: ["provider", "region"] }, then: { properties: {
          failover: { type: "boolean", title: "Keep a copy in a second region", default: false } } } },
      ],
      "x-seikika-sections": [
        { title: "The service", inputs: ["name", "owner", "description"] },
        { title: "Where it runs", description: "You can move it later with another action.", inputs: ["provider", "account", "project", "region"] },
        { title: "Resilience", inputs: ["failover"] },
        { title: "Extras", inputs: ["features", "repository"] },
      ],
    } }],
};
const createdRun = {
  id: "run:created", entity: "template:service", action: "create-service", state: "succeeded", requested_by: "user:alex", started: "2026-11-25T12:00:00Z",
  inputs: { name: "ledger-api", owner: "group:payments", provider: "gcp" },
  outputs: {
    links: [{ title: "Open the repository", url: "https://forge.example.test/acme/ledger-api", icon: "github" }, { title: "First pipeline", url: "https://ci.example.test/ledger-api/1" },
      { title: "Clone address", url: "git@forge.example.test:acme/ledger-api.git" }],
    text: [{ title: "What to do next", content: "Clone the repository and run `make dev`.\nThe first deployment starts when you merge to main." }],
    commit: "4f2c91a",
  },
  verification: { held: true, held_before: false, postcondition: "entity.exists", snapshot },
  events: [{ at: "2026-11-25T12:00:00Z", state: "confirmed" }, { at: "2026-11-25T12:00:01Z", state: "running" },
    { at: "2026-11-25T12:02:00Z", state: "executor_succeeded" }, { at: "2026-11-25T12:03:00Z", state: "succeeded" }],
};
export const CreateServiceForm = story("actions", createReport);
/** What nobody can see is not sent, and it comes back with what the reader typed. */
export const CreateServiceConditions = {
  ...story("actions", createReport),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const cloud = await canvas.findByLabelText(/^Cloud/);
    const where = within(canvas.getByRole("group", { name: "Where it runs" }));
    await userEvent.type(where.getByLabelText(/AWS account/), "123456789012");
    await expect(canvas.queryByRole("group", { name: "Resilience" })).toBeNull();
    await userEvent.selectOptions(where.getByLabelText(/^Region/), "US East (Virginia)");
    await userEvent.click(within(canvas.getByRole("group", { name: "Resilience" })).getByLabelText("Keep a copy in a second region"));
    await userEvent.selectOptions(cloud, "Google Cloud");
    await expect(where.queryByLabelText(/AWS account/)).toBeNull();
    await expect(where.getByLabelText(/^Region/)).toHaveValue("europe-west1");
    await userEvent.selectOptions(cloud, "Amazon Web Services");
    await expect(where.getByLabelText(/AWS account/)).toHaveValue("123456789012");
    await expect(where.getByLabelText(/^Region/)).toHaveValue("us-east-1");
    await expect(canvas.getByLabelText("Keep a copy in a second region")).toBeChecked();
    await userEvent.selectOptions(cloud, "Google Cloud");
    await userEvent.type(where.getByLabelText(/Google Cloud project/), "acme-ledger");
  },
};
export const CreateServiceProblems = {
  ...story("actions", createReport),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/^Name/), "Ledger API");
    await userEvent.type(canvas.getByLabelText(/AWS account/), "1234");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    const name = canvas.getByLabelText(/^Name/);
    await expect(name).toHaveFocus();
    await expect(name).toHaveAccessibleDescription(/Try “ledger-api”/);
    await expect(canvas.getByLabelText(/AWS account/)).toBeInvalid();
    await expect(canvas.getByLabelText(/^Owner/)).toHaveAccessibleDescription(/Enter a value for Owner/);
  },
};
/** From the filled form to what the action says it made. */
export const CreateServiceDone = {
  ...story("actions", createReport),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/^Name/), "ledger-api");
    const owner = canvas.getByLabelText(/^Owner/) as HTMLInputElement;
    await userEvent.type(owner, "pay");
    await expect([...owner.list!.options].map(option => [option.value, option.label])).toEqual([["group:payments", "Payments"]]);
    await userEvent.clear(owner);
    await userEvent.type(owner, "group:payments");
    await expect(owner).toHaveAccessibleDescription(/Payments/);
    await userEvent.selectOptions(canvas.getByLabelText(/^Cloud/), "Google Cloud");
    await userEvent.type(canvas.getByLabelText(/Google Cloud project/), "acme-ledger");
    await userEvent.click(within(canvas.getByRole("group", { name: "Add to the service" })).getByLabelText("Cache"));
    await userEvent.type(canvas.getByLabelText(/Search to add/), "group:search");
    await userEvent.click(canvas.getByRole("button", { name: "Add" }));
    await expect(canvas.getByLabelText(/^Also review changes/)).toHaveValue("group:search");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    const review = within(await canvas.findByRole("region", { name: "Review request" }));
    const value = (term: string) => review.getByText(term, { selector: "dt" }).nextElementSibling;
    await expect(value("Region")).toHaveTextContent("europe-west1");
    await expect(value("Add to the service")).toHaveTextContent(/^db, cache$/);
    await expect(value("Repository")).toHaveTextContent('{ "visibility": "internal" }');
    await expect(review.queryByText("AWS account")).toBeNull();
    await userEvent.click(review.getByRole("button", { name: "Run action" }));
    await canvas.findByRole("link", { name: "Open the repository" });
    await canvas.findByText("git@forge.example.test:acme/ledger-api.git");
  },
};
export const ActionRunOutputs = story("actions?run=run%3Acreated", createReport);
export const SessionExpired = story("operations", report, 200, { opsUnauthenticated: true });
export const ConnectionLost = story("overview", report, 200, { reportConnectionLost: true });
export const OperationsForbidden = story("operations", report, 200, { opsForbidden: true });
export const ConnectorUnavailable = story("operations", report, 200, { connectorFailed: true });
export const OperationsUnavailable = story("operations", report, 200, { opsUnavailable: true });
export const OperationsRecovered = {
  ...story("operations", report, 200, { opsUnavailable: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole("button", { name: "Retry" }));
    await canvas.findByText("No problems found");
  },
};
export const StandardDecisions = story("standard-decisions");
export const Assessments = story("assessments", assessments);
export const AssessmentRun = story("assessment/" + encodeURIComponent("assessment:crate-design/crate:seikika-expr"), assessments);
export const AssessmentRubric = story("rubric/" + encodeURIComponent("rubric:seikika/assessment-quality"), assessments);
export const Loading = story(entityRoute, null, 503);
const filling = { ...report, catalog: { Group: ["group:payments"] }, entities: {}, entityOverview: {}, scores: {} };
export const StillReadingHome = {
  ...story("overview", filling, 200, { reading: 2, owned: [] }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByText(/still reading 2 of its sources/);
    await canvas.findByText("Nothing your teams own has been read yet.");
    await expect(canvas.queryByText("Nothing right now.")).toBeNull();
  },
};
export const StillReadingEntity = {
  ...story(entityRoute, filling, 200, { reading: 2 }),
  play: async ({ canvasElement }) => {
    await within(canvasElement).findByRole("heading", { name: "Not read yet" });
  },
};
export const Opening = story(entityRoute, report, 200, { neverAnswers: true });
export const SignIn = story("overview", { title: "Authentication required" }, 401);
/** No browser can sign in here, so no link says that one could. */
export const TokensOnly = story("overview", { title: "unauthenticated", sign_in: null }, 401);
export const Missing = story("entity/service%3Amissing");

export const PublicCatalog = story("overview", {
  portal: "Public demo",
  publicCatalog: true,
  catalog: { Repository: ["repository:ledger"] },
  entityOverview: { "repository:ledger": {
    title: "example/ledger", repositoryUrl: "https://github.com/example/ledger",
  } },
  scorecards: {},
  scores: {},
});

export const GuestReport = story("overview", { ...report, viewer: undefined, viewerMethod: "guest" });
export const GuestReportDifferentScorecard = story("overview", {
  ...report, viewer: undefined, viewerMethod: "guest",
  scorecards: { recovery: { ...report.scorecards.readiness, title: "Recovery readiness" } },
  scores: { recovery: report.scores.readiness }, campaigns: {},
});
export const GuestReportWithoutScorecards = story("overview", {
  ...report, viewer: undefined, viewerMethod: "guest", scorecards: {}, scores: {},
});

// Two scoped pages disagree on their snapshot; a retry returns a consistent result.
export const ScopedSearchChanged = {
  render: () => ({
    setup() {
      let firstPages = 0;
      const request: PortalApi = async (path, init) => {
        if (path.startsWith("/v1/search?")) return { status: 200, snapshot: "demo-1", body: { items: [], total: 0 } };
        const { cursor } = JSON.parse(String(init?.body)).variables;
        if (cursor) return { status: 200, snapshot: "demo-2", body: { data: { entities: { items: [entity] } } } };
        if (firstPages++ === 0) return { status: 200, snapshot: "demo-1", body: { data: { entities: { items: [], next_cursor: "next" } } } };
        return { status: 200, snapshot: "demo-2", body: { data: { entities: { items: [entity] } } } };
      };
      provide(portalApi, request);
      return () => h("main", { id: "report-body", tabindex: -1 }, h(PortalLiveView, { mode: "search", query: "checkout", projected: report, scoped: true }));
    },
  }),
};

export const ScopedSearchInvalidCursor = {
  render: () => ({
    setup() {
      let firstPages = 0;
      const request: PortalApi = async (path, init) => {
        if (path.startsWith("/v1/search?")) return { status: 200, snapshot: "demo-1", body: { items: [], total: 0 } };
        const { cursor } = JSON.parse(String(init?.body)).variables;
        if (cursor || firstPages++ === 0) return { status: 200, snapshot: "demo-1", body: { data: { entities: { items: [], next_cursor: "next" } } } };
        return { status: 200, snapshot: "demo-1", body: { data: { entities: { items: [entity] } } } };
      };
      provide(portalApi, request);
      return () => h("main", { id: "report-body", tabindex: -1 }, h(PortalLiveView, { mode: "search", query: "checkout", projected: report, scoped: true }));
    },
  }),
};

export const ScorecardOverTime = {
  ...story("scorecard/readiness", report, 200, { history: true }),
  play: async ({ canvasElement }: { canvasElement: HTMLElement }) => {
    const chart = await within(canvasElement).findByRole("slider", { name: "Entities by level on each day" });
    chart.focus();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(chart).toHaveAttribute("aria-valuetext", expect.stringContaining("4 none, 8 silver"));
  },
};
export const CampaignOverTime = story("campaign/production", report, 200, { history: true });
export const EntityChanges = story("entity/" + encodeURIComponent(id), report, 200, { history: true });
