import { h, provide } from "vue";
import { userEvent, within } from "storybook/test";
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

function story(route: string, data: unknown = report, status = 200, options: { previewFails?: boolean; neverAnswers?: boolean; opsForbidden?: boolean; opsUnavailable?: boolean; connectorFailed?: boolean; opsUnauthenticated?: boolean; reportConnectionLost?: boolean; dispatchUncertain?: boolean; detailUnavailable?: boolean; ownershipRestricted?: boolean; detailSnapshotMismatch?: boolean; inbox?: unknown[]; inboxUnavailable?: boolean; owned?: { id: string; levels: Record<string, string>; failing: string[] }[] } = {}) {
  const makeRequest = (): PortalApi => {
    let opsAttempts = 0;
    let reportAttempts = 0;
    let dispatchAttempts = 0;
    let detailAttempts = 0;
    let inbox = (options.inbox ?? []) as { id: string; read: boolean }[];
    let muted = ["deploys"];
    let email = true;
    return async (path, init) => {
      const json = (body: unknown, status = 200, at = snapshot) => ({ status, body, snapshot: at });
      const url = new URL(path, "https://portal.example.com");
      if (url.pathname === "/v1/views/report") {
        if (options.neverAnswers) return new Promise(() => {});
        if (options.reportConnectionLost && reportAttempts++ === 0) throw new Error("Connection lost");
        return json(data, status);
      }
      if (url.pathname === "/v1/entities") return json({ items: url.searchParams.get("q") === "missing" ? [] : [entity] });
      if (url.pathname === "/v1/views/home") {
        if (url.searchParams.has("public_catalog")) {
          const report = data as ReportData | null;
          return report?.publicCatalog || report?.viewerMethod === "guest" ? json(data) : json(null, 204);
        }
        return json({ teams: ["group:payments"], owned: options.owned ?? [{ id, levels: { readiness: "silver" }, failing: [] }] });
      }
      if (url.pathname === "/v1/views/ops" && options.opsUnauthenticated) return json({ title: "Authentication required" }, 401);
      if (url.pathname === "/v1/views/ops" && options.opsForbidden) return json({ title: "Access denied", detail: "Operations is available to portal administrators." }, 403);
      if (url.pathname === "/v1/views/ops" && options.opsUnavailable && opsAttempts++ === 0) return json({ title: "Operations unavailable", detail: "Try loading operations again." }, 503);
      if (url.pathname === "/v1/views/ops" && options.connectorFailed) return json({
        snapshot, input_version: 3, recompute_ms: 12,
        connectors: [{ name: "git", runtime: "in-image", registered: null, last_read: { service: null } }],
        pending_commands: [], unverified_ownership: [], orphans: [],
        diagnostics: [{ code: "connector-unavailable", location: "git", message: "The connector could not be reached." }],
      });
      if (url.pathname === "/v1/views/ops") return json({
        snapshot, input_version: 3, recompute_ms: 12,
        connectors: [{ name: "git", runtime: "in-image", registered: "2026-11-25T12:00:00Z", last_read: { service: "2026-11-25T12:00:00Z" } }],
        notifications: [
          { channel: "email", waiting: 1, sent: 42, skipped: 7, failed: 0, unknown: 0, problem: null },
          { channel: "webhook:chat", waiting: 0, sent: 12, skipped: 0, failed: 2, unknown: 1, problem: "the receiver answered 404" },
          { channel: "webhook:pager", off: true, problem: "its url could not be resolved" },
        ],
        pending_commands: [], unverified_ownership: [], orphans: [], diagnostics: [],
      });
      if (url.pathname.startsWith("/v1/views/entity/") && options.detailUnavailable && detailAttempts++ === 0) return json({ detail: "Unavailable" }, 503);
      if (url.pathname.startsWith("/v1/views/entity/")) return json({
        actions: [{ name: "refresh-slo", description: "Read the latest SLO data", allowed: true }],
        freshness: [{ connector: "git", kind: "service", last_read: "2026-11-25" }],
      }, 200, options.detailSnapshotMismatch ? "demo-2" : snapshot);
      if (init?.method === "POST" && url.pathname.endsWith("/refresh")) return json({ commands: ["demo"] }, 202);
      if (url.pathname.startsWith("/v1/commands/")) return json({ status: "succeeded", snapshot });
      if (url.pathname.endsWith("/explain") && options.ownershipRestricted) return json({ detail: "Restricted" }, 403);
      if (url.pathname.endsWith("/explain")) return json({ authority: { status: "verified", explanation: "The ownership claim matches the repository." } });
      if (url.pathname === "/v1/actions/request-review/previews" && options.previewFails) return json({ detail: "The preview service is unavailable. Try again." }, 503);
      if (url.pathname === "/v1/actions/request-review/previews") return json({
        effects: ["A review request will be sent to the payments team."],
        approval: { required: true, approvers: ["group:payments"] }, executor_preview: true, confirm_token: "demo-token",
      });
      if (url.pathname === "/v1/actions/request-review/runs") {
        if (options.dispatchUncertain && dispatchAttempts++ > 0) return json({ detail: "The service did not confirm the request." }, 503);
        return json({ id: "run:demo", state: "awaiting_approval", pending_approvers: ["group:payments"] }, 202);
      }
      if (url.pathname === "/v1/runs/run%3Ademo") return json(reviewRun);
      if (url.pathname === "/v1/runs/run%3Aproposal") return json(proposedRun);
      if (url.pathname === "/v1/runs/run%3Adelegated") return json(delegatedRun);
      if (url.pathname === "/v1/runs/run%3Averified") return json(verifiedRun);
      if (url.pathname === "/v1/runs") return json({ runs: [reviewRun, verifiedRun] });
      if (url.pathname === "/v1/rebellion" && init?.method === "POST") return json({ detail: "This review example cannot record decisions." }, 403);
      if (url.pathname === "/v1/rebellion") return json({
        assignments: [{ binding: { id: "review-safety", scope: id, standard: "readiness", rule: "runbook",
          issuer: "group:platform", revision: "demo-1" }, actions: ["challenge"] }], cases: [],
      });
      if (url.pathname === "/v1/notifications/unread") return json({ unread: inbox.filter((n) => !n.read).length, more: false });
      if (url.pathname === "/v1/notifications/read") {
        const body = JSON.parse(String(init?.body));
        inbox = inbox.map((n) => body.through || body.notifications.some((seen: { id: string }) => seen.id === n.id)
          ? { ...n, read: body.read ?? true } : n);
        return json(null, 204);
      }
      if (url.pathname === "/v1/notifications" && options.inboxUnavailable) return json({ title: "Notifications unavailable", detail: "The inbox is unavailable; try again." }, 502);
      if (url.pathname === "/v1/notifications") return json({
        notifications: inbox.filter((n) => url.searchParams.get("unread") !== "true" || !n.read), next: null,
      });
      if (url.pathname === "/v1/notifications/settings") {
        const body = JSON.parse(String(init?.body ?? "{}"));
        muted = [...new Set([...muted, ...body.mute ?? []])].filter((name) => !body.unmute?.includes(name));
        email = body.email ?? email;
        return json({ muted, email });
      }
      if (url.pathname === docsBase) return json({ items: [{ path: "openapi.yaml", title: "Refunds API", section: [], format: "openapi" }] });
      if (url.pathname === docsBase + "/openapi.yaml") return json({ title: "Refunds API", operation: refundOperation });
      if (url.pathname === "/v1/me") return json({ user: "user:alex", admin: !options.opsForbidden });
      if (url.pathname === "/v1/snapshot") return json({ snapshot });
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
const entityRoute = "entity/" + encodeURIComponent(id);
export const Home = story("overview");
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
/** A reader with nothing to do is told what was checked. */
export const HomeInGoodOrder = {
  ...story("overview", plainReport, 200, { owned: [{ id: "component:ledger", levels: {}, failing: [] }] }),
  play: async ({ canvasElement }) => {
    await within(canvasElement).findByText("Nothing right now.");
  },
};
/** The inbox cannot be read, which must not look like an empty one. */
export const HomeWithoutInbox = {
  ...story("overview", plainReport, 200, { owned: [{ id: "component:ledger", levels: {}, failing: [] }], inboxUnavailable: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await canvas.findByText(/could not be read/);
    if (canvas.queryByText("Nothing right now.")) throw new Error("an unread inbox looks empty");
  },
};
/** Its owner and a dependency are not in the catalog, and the page says so. */
export const EntityWithMissingReferences = story("entity/" + encodeURIComponent("component:importer"), plainReport);
export const ComponentList = story("catalog/Component?view=grid", plainReport);
export const Catalog = story("catalog/Service");
export const Search = story("search?q=checkout");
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
export const NotificationsEmpty = story("notifications");
export const NotificationsUnavailable = story("notifications", report, 200, { inboxUnavailable: true });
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
export const ActionDispatchUncertain = story("actions", actionReport, 200, { dispatchUncertain: true });
export const ActionPreviewError = {
  ...story("actions", actionReport, 200, { previewFails: true }),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(await canvas.findByLabelText(/Reason/), "Review the service before launch.");
    await userEvent.click(canvas.getByRole("button", { name: "Preview action" }));
    await canvas.findByRole("alert");
  },
};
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
    await canvas.findByText("No diagnostics to show.");
  },
};
export const StandardDecisions = story("standard-decisions");
export const Assessments = story("assessments", assessments);
export const AssessmentRun = story("assessment/" + encodeURIComponent("assessment:crate-design/crate:seikika-expr"), assessments);
export const AssessmentRubric = story("rubric/" + encodeURIComponent("rubric:seikika/assessment-quality"), assessments);
export const Loading = story(entityRoute, null, 503);
export const Opening = story(entityRoute, report, 200, { neverAnswers: true });
export const SignIn = story("overview", { title: "Authentication required" }, 401);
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
      const request: PortalApi = async (path) => {
        const cursor = new URL(path, "https://portal.example.com").searchParams.get("cursor");
        if (cursor) return { status: 200, snapshot: "demo-2", body: { items: [entity] } };
        if (firstPages++ === 0) return { status: 200, snapshot: "demo-1", body: { items: [], next_cursor: "next" } };
        return { status: 200, snapshot: "demo-2", body: { items: [entity] } };
      };
      provide(portalApi, request);
      return () => h(PortalLiveView, { mode: "search", query: "checkout", projected: report, scoped: true });
    },
  }),
};

export const ScopedSearchInvalidCursor = {
  render: () => ({
    setup() {
      let firstPages = 0;
      const request: PortalApi = async (path) => {
        const cursor = new URL(path, "https://portal.example.com").searchParams.get("cursor");
        if (cursor || firstPages++ === 0) return { status: 200, snapshot: "demo-1", body: { items: [], next_cursor: "next" } };
        return { status: 200, snapshot: "demo-1", body: { items: [entity] } };
      };
      provide(portalApi, request);
      return () => h(PortalLiveView, { mode: "search", query: "checkout", projected: report, scoped: true });
    },
  }),
};
