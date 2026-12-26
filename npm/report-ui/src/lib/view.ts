/** The core's compact view facts (`views` in the report, seikika.com/view/v1) on the entity header. */
import { type EntityOverview, safeWebHref } from "@seikika/ui/entity";
import type { EntityViewFacts } from "../types";

const sourceWords: Record<string, string> = { kind: "kind owner", portal: "portal owner", steward: "term steward" };

/**
 * Applies the core's owner and source location to an entity overview. The core names the owner
 * from the ownership field, the kind or the portal, so a free-form `owner` field no longer stands
 * in for it. In a federated view it may be the term's steward, and `team` names the team whose
 * portal reports the entity when that isn't the owner. Reports from before `views` keep the
 * overview as it is.
 */
export function withViewFacts(overview: EntityOverview, facts?: EntityViewFacts): EntityOverview {
  if (!facts) return overview;
  const out = { ...overview };
  const owner = facts.owner;
  // A team or person is not owned by whoever runs the portal.
  const principal = /^(?:group|user):/.test(overview.id) && (owner?.source === "portal" || owner?.source === "kind");
  if (principal) delete out.owner;
  else if (owner?.owner) {
    out.owner = owner.owner;
    const how = owner.source === "ownership" ? owner.status ?? undefined : sourceWords[owner.source];
    const team = owner.team && owner.owner !== `group:${owner.team}` ? `reported by team ${owner.team}` : undefined;
    out.ownershipStatus = [how, team].filter(Boolean).join("; ") || undefined;
  }
  const href = safeWebHref(facts.location?.url);
  if (href && !out.links.some(link => link.href === href)) out.links = [...out.links, { href, label: "Source" }];
  return out;
}
