/** One event of the portal's audit log (`GET /v1/audit`). */
export interface AuditEvent {
  seq: number;
  id: string;
  at: string;
  event: string;
  outcome: "success" | "refused" | "failed" | "unknown";
  reason?: string;
  actor?: { user?: string; subject?: string; method: string; credential?: string };
  target?: string;
  request?: { method: string; route: string; via: string; address?: string; forwarded_for?: string; trace_id?: string };
  count: number;
  last_at?: string;
  detail?: Record<string, unknown>;
}

/** What was tried, which the outcome beside it completes. One that is missing here is shown by its own name. */
export const EVENTS: Record<string, string> = {
  "sign-in": "Sign in",
  "sign-out": "Sign out",
  read: "See something",
  "token.create": "Create an access token",
  "token.revoke": "Revoke an access token",
  "surface.token": "Get a token of an API",
  "surface.open": "Use another API",
  "action.run": "Ask for an action",
  "action.preview": "Preview an action",
  "run.decide": "Decide on a request",
  "run.cancel": "Cancel a request",
  "run.verify": "Check a request again",
  "run.finish": "End of an action",
  "field.write": "Change a field",
  "decision.record": "Take part in a standard decision",
  "connector.resync": "Read a source again in full",
  "entity.refresh": "Refresh an entry",
  "announcement.send": "Send an announcement",
  "announcement.withdraw": "Take back an announcement",
  "plan.compare": "Compare a changed configuration",
  "policy.change": "New configuration of the portal",
  "access.change": "New administrators or permissions on the portal",
  "audit.read": "Read the audit log",
  "audit.gap": "Lost events",
};

export const OUTCOMES: Record<AuditEvent["outcome"], string> = {
  success: "Done",
  refused: "Refused",
  failed: "Did not work",
  unknown: "Not known whether it worked",
};

/** Who did it, as well as the portal knows: a token that was refused has only an id. */
export function doer(event: AuditEvent): string {
  const actor = event.actor;
  if (!actor) return event.request ? "Nobody signed in" : "The portal";
  // A name from elsewhere may look like a catalog user's.
  if (!actor.user && actor.subject) return "subject:" + actor.subject;
  return actor.user ?? (actor.credential ? "Token " + actor.credential : "Nobody signed in");
}

/** The rest of an event, for the few who need it: names and values, without what the row shows. */
export function particulars(event: AuditEvent): [string, string][] {
  const { actor, request, detail } = event;
  const text = (value: unknown) => Array.isArray(value) ? value.join(", ") : String(value);
  const all: [string, unknown][] = [
    ["Reason", event.reason],
    ["Proved by", actor?.method],
    ["Known to the provider as", actor?.user && actor.subject !== actor.user ? actor.subject : undefined],
    ["Token", actor?.credential],
    ["Request", request && `${request.method} ${request.route}${request.via === "mcp" ? ", over MCP" : ""}`],
    ["Address", request?.address],
    ["Forwarded for, as sent", request?.forwarded_for],
    ["Trace", request?.trace_id],
    ["Last of them", event.last_at],
    ...Object.entries(detail ?? {}),
    ["Event", event.event],
    ["Id", event.id],
  ];
  return all.filter(([, value]) => value != null && value !== "").map(([name, value]) => [name, text(value)]);
}
