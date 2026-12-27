# Dashboards, Trends and UI Customisation

*Status: decision (2026-11-19). **Replaces the earlier "canvases" design.** Addresses red-team gap
A2 (dashboards, reports, trends).*

## 1. Decision

1. **No user-authored dashboards inside Seikika.** Personal and ad-hoc dashboards are built in the
   tools agents and people already use, such as **Claude Artifacts** or **Cursor Canvas**, connected
   to the **Seikika MCP server**.
   - Those runtimes already provide sandboxed generated UI, sharing and iteration.
   - Seikika provides the data, with permissions enforced by its MCP and API layer.
   - This removes the confused-deputy risks of user-authored canvases running inside the portal
     ([principal-review.md](../principal-review.md) §1.5).
2. **UI customisation is for Seikika operators only, in code.** Operators extend the portal UI with
   **Vue views** on `@seikika/ui` ([frontend.md](./frontend.md)) in the portal repo. Those
   views are reviewed, tested (Storybook page stories) and versioned like every other part of the
   program.
3. **Seikika ships good built-in views:**
   - portal home and team home
   - scorecard overview
   - initiative burndown
   - ownership coverage
   - portal health (meta catalog)
   - connector freshness
   - agent activity

## 2. What Seikika provides so external dashboards are good

- **A history store, so trends exist** *(levels, rule outcomes and owners by day are built, §5; the rest is Phase 2)*. It is an append-only archive of derived-output deltas
  ([incremental-computation.md](./incremental-computation.md) §3):
  - scores per (rule, entity) on change
  - daily roll-ups per (scorecard, group, level)
  - fact history
  - catalog counts and ownership coverage

  It records **the owner at the time**, so team trends survive reorganisations. Retention is set in
  code.
- **MCP tools and resources for analysis:**
  - `trend(scorecard | fact, group_by, range)`
  - `rollup(scorecard, by)`
  - `distribution(field, by)`
  - `history(ref, range)`
  - `as_of(ref, time)`

  These return compact tables designed to be dropped straight into a generated chart.
- **Permissions apply as usual.** Every MCP and API answer is shaped by the caller's ReBAC
  permissions and facet labels, including declassified summaries with minimum-cardinality rules
  ([authorization.md](../authorization.md) §4.2). An artifact built by one person and viewed by another
  runs its MCP calls as the viewer, in the viewer's own client.
- **Agent Skills** ship in the box, e.g. "build a scorecard dashboard", "initiative report",
  "ownership gaps by team". They teach agents which MCP tools to call and how to chart the results.

## 3. Operator-defined views (code)

```ts
// views/security-overview.tsx (operator-owned, in the portal repo)
export const meta = { title: "Security posture", owner: "group:default/security", slots: ["nav:security", "team-home"] };
export default function SecurityOverview() { /* uses @seikika/ui-sdk hooks; same permission shaping as the API */ }
```

- Views are built by `seikika build`, snapshot-tested with fixtures as two different principals, and
  are meta-catalog entities with owners.
- Views read data through the same typed hooks as the API (`useEntities`, `useScores`,
  `useScoreHistory`, `useGraph`). They have no extra privileges.

## 4. Reports

Scheduled reports (a weekly team digest, a monthly initiative report) are **notification templates**
rendered per recipient with the recipient's permissions ([notifications.md](./notifications.md)).
They are not dashboards.

## 5. The history of results, as built

A portal with Postgres records what each entity scored, by day ([D01MATYNC7QKF9R8R61Z5H7RN70](../decisions/D01MATYNC7QKF9R8R61Z5H7RN70.md)). This is the box
remembering; charts over it stay outside unless a page needs them.

| Part | What it does |
|---|---|
| Table `seikika.score_history` | A row says from which day a result holds: level, rule outcomes and the owner then. A result that stays is one row; a day has one at most |
| Recording | Every instance looks each 5 minutes for a new snapshot and writes what differs. It waits until all sources were read once and skips a snapshot that is not the published one |
| `history.days` | Days kept, 400 by default and 1,100 at most; 0 records nothing. Once a day the portal drops older rows, and those of entities and scorecards that are gone after the same time |
| `GET /v1/scorecards/{name}/history` | Entities per level on each day. `rule` counts the outcomes of one rule and needs its details; `owner` counts only while that group or user owned the entity |
| `GET /v1/campaigns/{name}/history` | How many met the campaign as it is defined now |
| `GET /v1/entities/{id}/history` | The days on which its results changed |
| MCP `result_history` | The same three reads |

A read counts only entities that the caller may see now, so a curve tells nobody of an entity they cannot open. An
entity that left the catalog is in no count. Without Postgres the reads answer 404 and say why.

## 6. Sources

- Cursor Canvas: [cursor.com/blog/canvas](https://cursor.com/en/blog/canvas)
- Claude Artifacts:
  [What are artifacts](https://support.claude.com/en/articles/9487310-what-are-artifacts-and-how-do-i-use-them) ·
  [Publishing and sharing](https://support.claude.com/en/articles/9547008-publishing-and-sharing-artifacts)
