# Minimal UI (v1)

*Status: design, 2026-11-20 (decisions D56–D58). The built-in web UI that ships in the base image.
Builds on [frontend.md](./frontend.md) (UX bar, design system, Storybook) and the UI extension
contract in [v1-spec.md](../v1-spec.md) §7.6. Planned here because it changes the API.*

> **Implementation status (M4 done; campaigns D01M7Y11G0YZT23W26Z9D3XW68Y):** the read pages (home, entity, scorecard, campaign, ops) over the
> `/v1/views/*` endpoints and [registered GraphQL reads](../../experiments/graphql/README.md),
> embedded in the binary with a strict CSP, with refresh and redaction
> markers. **Not yet:** the `/v1/events` SSE stream (the UI polls `/v1/snapshot`).

---

## 1. Conclusion

The minimal UI is a **read-mostly single-page app** for people who aren't using an agent: find
things, see who owns them and why, see standards and how to fix them, refresh stale data, and run,
approve and follow actions. It is built with the default kit (Astro + Vue on `@seikika/ui`), compiled into
the Seikika release and served by the server. **It mounts through the same UI extension contract as
operator bundles**, so the contract is exercised from day one.

Planning it exposed four API needs that v1-spec lacked:

| # | Need | Decision |
|---|---|---|
| 1 | **Composite view endpoints** and automatic batching for compatible portal reads | D56 |
| 2 | **Approvals API**, and approvals stay **human-only** in v1 (not exposed to agent tokens or MCP) | D57 |
| 3 | **A form-renderable subset of JSON Schema** for action inputs, enforced by `seikika validate`, so every action gets a usable generated form | D58 |
| 4 | **A snapshot event stream** (SSE) so pages show "newer data available" and refresh results without polling | part of D56 |

## 2. Pages

| Route | Page | For | Data (one request) | Interactions |
|---|---|---|---|---|
| `/` | **Home** | Everyone | `GET /v1/views/home`: my teams, their entities with failing rules, my runs, approvals waiting for me | Search box; jump to items |
| `/search?q=` | **Search** | Everyone | `GET /v1/entities?q=` (Postgres full-text) and `GET /v1/search` for pages and API operations | Filter by kind; keyboard navigation |
| `#docs`, `#docs?entity=&page=&focus=` | **Documentation** | Everyone signed in | `GET /v1/docs`, `GET /v1/entities/{id}/docs` and one page ([documents.md](./documents.md)) | Page list; next and previous; one API operation at a time |
| `/c/:kind` | **Catalog list** | Everyone | `GET /v1/entities?kind=&filter=&fields=` | Column choice from the kind's fields; CEL filter box with examples; URL holds state |
| `/e/:id` | **Entity page** | Everyone | `GET /v1/views/entity/{id}`: fields with provenance, ownership evidence, relations (both directions, capped), scorecard summaries and details (facet-shaped), available actions, snapshot and per-connector freshness | **Refresh** (command → progress → new snapshot); edit **native** fields inline (revision, reason); open an action |
| `/e/:id` (section) | **Workloads** | Whoever may view the entity | `GET /v1/entities/{id}/workloads` ([kubernetes-workloads.md](./kubernetes-workloads.md)) | Open a workload's pods, services and addresses; **Refresh** reads them again. Its events, CPU, memory and, where allowed, logs are read from the cluster when opened |
| `/e/:id` (section) | **Tools** | Whoever may view the entity and holds the panel's facet | `GET /v1/entities/{id}/panels`, then one request for each panel ([tool-panels.md](./tool-panels.md)) | Open a line in its tool; **Read again** asks the tool |
| `#tech-radar` | **Tech radar** | Everyone, if a kind has `ringOrder` and `quadrantOrder` | `GET /v1/entities?kind=Technology` | Open an entry from the drawing or the list beneath it |
| `/e/:id/scorecards/:name` | **Rule details** | Owners (details facet) | Included in the entity view | Fix text, observed values, `explain` link |
| `/s/:name` | **Scorecard** | Everyone (summaries) | `GET /v1/views/scorecard/{name}`: level distribution, entities by level, worst rules | Filter by team |
| `/cgn/:name` | **Campaign** | Everyone | `GET /v1/views/campaign/{name}`: progress vs target, entities not meeting includes | Open included scorecards |
| `/e/:id/actions/:action` | **Action** | Permitted users | `GET /v1/actions/{name}?entity=` + options + previews | Generated form (or an operator bundle in the `action:` slot), live preview, confirm, approval notice |
| `/runs/:id` | **Run** | Requester, approvers, owners | `GET /v1/runs/{id}` + SSE events | Timeline including "checking the result"; cancel; final state with snapshot |
| `/runs` | **My runs** | Everyone | `GET /v1/runs?mine=true` | — |
| `/approvals` | **Approvals** | Approvers | `GET /v1/approvals?mine=true` | Approve or reject with a comment (D57) |
| `/ops` | **Operations** | Portal admins (`operator` facet) | `GET /v1/views/ops`: snapshot lag and recompute time, connectors (registration, heartbeat, last sync, errors), pending commands, diagnostics (map errors, unverified claims, held deletes), and by kind what one source reports and the listing source leaves out (`unlisted`) | Trigger resync; open diagnostics |

The catalog includes a [schema map and direct entity connections](catalog-maps/opportunities.md) (D01M9G59GF9TW9PFK0HERD6EFZ1). Both read the current snapshot.

**Deferred in the minimal UI (v1):** general graph querying, dashboards (users build them over MCP,
D19), editing git- or connector-sourced fields (an explanation and a link to the source instead), and
admin configuration of any kind (D2).

## 3. Behaviour that must hold on every page

- **Reading honesty:** `/v1/snapshot` counts the sources whose first read is not in the catalog yet
  (`reading`). Until it is zero every page says so, takes each newer snapshot without asking, and says
  "Not read yet" instead of "Not found". Operations and, for administrators, Home name the sources that failed.
- **Snapshot honesty:** every page shows its snapshot "as of" time. When the event stream reports a
  newer snapshot, a non-intrusive "Newer data — update" appears; after a refresh or run, the page
  moves to the snapshot the command or run returned (read-your-writes, P8).
- **Redaction:** a hidden facet renders as a placeholder that says which relation is needed and who
  holds it (for example "Visible to members of group:payments"), never as an empty value (D15).
- **Provenance:** every field has a hover or disclosure showing its source and, for losing sources,
  the value they had (P3). Ownership shows its status and evidence (claim, CODEOWNERS rule).
- **Actions match the agent experience:** the same labels, disabled reasons, preview text and run
  states as MCP ([action-runs.md](./action-runs.md)).
- **Quality bar** from [frontend.md](./frontend.md) §1: keyboard-first, WCAG 2.2 AA, deep-linkable,
  dark mode, skeletons instead of spinners.

## 4. Generated action forms (D58)

Action inputs must use a **form-renderable subset** of JSON Schema, checked by `seikika validate`.
It holds what a form converted from a Backstage software template needs
([D01MAT7Y5M6MQYNVJY82821M1WH](../decisions/D01MAT7Y5M6MQYNVJY82821M1WH.md)):

| Allowed | Rendered as |
|---|---|
| `string` (+ `minLength`, `maxLength`, `pattern`, `format`) | Text field. The browser checks lengths and `pattern`; the server also checks `format` |
| `string` with `x-seikika-widget: textarea` | Text field with several lines. A widget name the form does not know changes nothing |
| `string` with `x-seikika-entities: [Kind, …]` | Text field that suggests entities of those kinds by name and submits the id. Other text is accepted |
| `enum` (+ `enumNames`, one label for each value) or `enumFrom` | Select |
| `integer` / `number` (+ bounds) | Number field |
| `boolean` | Checkbox; an optional one without a default is a select with "Not specified" |
| `array` whose `items` have an `enum` (+ `enumNames`) | Group of checkboxes |
| `array` of strings | Text area with one entry on each line. With `x-seikika-entities` on `items`, a search field adds entities to it |
| `array` of another scalar | JSON text |
| `object` one level deep, with `required`, and `additionalProperties: false` ([D01M86J769VGE6K5FJJQ76EP4AA](../decisions/D01M86J769VGE6K5FJJQ76EP4AA.md)) | Field group. Inputs that aren't declared are refused either way. Without `properties` it stays JSON text |
| `title`, `description`, `default`, `x-seikika-placeholder` | Label, help text, starting value, placeholder. `examples` is accepted and not shown |

Two keywords apply to the whole form and are allowed only on `inputs` itself:

| Keyword | Meaning |
|---|---|
| `allOf: [{if, then, else?}]` | Fields that apply only while a condition holds |
| `x-seikika-sections: [{title, description?, inputs}]` | Groups and orders the fields. Each input is in at most one section, unlisted inputs come last, and a section with nothing to show is left out |

**Conditions.** `if` compares inputs with constants: `properties: {<input>: {const | enum | not: {const |
enum}}}` and `required`, combined with `allOf`, `anyOf` and `not`. JSON Schema decides, so a comparison
passes for a missing input; add `required` when it must be there. `then` and `else` take `properties` and
`required`, with the field rules above. One input can have another schema in each branch. `enumFrom` stays
at the top level, because its options are computed for each entity before anyone fills in the form. With
`allOf`, `additionalProperties: false` on `inputs` is an error: JSON Schema would refuse every input that a
branch adds.

| Who | Does |
|---|---|
| Validator | Refuses a condition or a section that names an input the action does not have, and a kind that the portal does not declare |
| Server | Fills in the defaults of branches that hold, repeatedly, since one default can make another branch hold. Refuses an input whose branch does not hold and says when it applies. `crates/seikika-model/src/action_inputs.rs` decides, for previews, the CLI and MCP |
| Form | Shows a conditional field after the input that decides about it. Never sends a hidden field, and restores its value when the condition holds again. `npm/report-ui/src/lib/action-form.ts` decides |

The server does not check that a value of an `x-seikika-entities` field exists. An error would tell the
requester about entities that they may not see. The suggestions come from the catalog the page already
holds for its reader. An action that needs a real entity checks it in its executor.

Not allowed: `oneOf`, a condition inside a nested object or a branch, nested arrays, `$ref`, free-form
objects. Actions that need more use an operator UI bundle (tier 3).

**Outputs.** A run whose `outputs` hold `links: [{title, url, icon?}]` or `text: [{title, content}]` shows
them on its progress and details pages. Only an `http` or `https` address becomes a link. Text is shown as
it is, without Markdown or HTML, because an executor's output is not trusted markup.

## 5. Packaging and security

- Built with Astro in the PNPM workspace and embedded in the binary; operators don't need
  Node unless they build their own bundles. The browser code is TypeScript, counted as the one
  front-end language outside D45's server-side budget (clarified by D56).
- Same-origin. Sessions come from the identity-aware proxy or OIDC. Mutations require a CSRF header
  token, and cookies are `SameSite=Strict`.
- Strict CSP: scripts only from the portal origin; operator bundles load from `/ui/bundles/<name>/<digest>/`
  ([ui-bundles.md](./ui-bundles.md)).
- The server enforces every permission; the UI only hides what the API already withholds.

## 6. API additions (into v1-spec §7.2)

| Method and path | Purpose |
|---|---|
| `GET /v1/views/home` | Home composite for the caller; `read_at` is the oldest last full read behind what their teams own, or null when one source was never read in full |
| `GET /v1/views/entity/{id}` | Entity page composite (facet-shaped; relations capped with cursors) |
| `GET /v1/views/scorecard/{name}` | Scorecard composite |
| `GET /v1/views/campaign/{name}` | Campaign composite |
| `GET /v1/views/ops` | Operations composite (`operator` facet) |
| `GET /v1/runs?mine=true` | The caller's runs |
| `GET /v1/approvals?mine=true` · `POST /v1/approvals/{id}/decision` | Approvals waiting for the caller; approve or reject with a comment (human sessions only, D57) |
| `GET /v1/events` (SSE) | Snapshot published, command completed and run transition events visible to the caller |

View endpoints are compositions of the same service-layer calls the other endpoints use, so they add
no new authorization paths. Their response shapes are part of the generated OpenAPI and the typed
client that operator bundles also use.

## 7. Budgets and tests

| Measure | Budget |
|---|---|
| View endpoint p95 (reference scale) | ≤ 150 ms |
| Entity page interactive (cold, fast 4G profile) | ≤ 2.5 s |
| JS shipped for the shell (gzip) | ≤ 200 KB, routes code-split |

- **Stories:** one per page × persona × state, with fixtures generated from the reference portal's
  `expected/` outputs, so UI and engine share data semantics. Story-based tests check a11y and
  interactions ([frontend.md](./frontend.md) §5).
- **End-to-end:** Playwright against `seikika dev` running the reference portal, covering A3/A4
  (redaction vs details), A6–A9 (action flow including a failed verification) and A11 (refresh).

## Sources

[frontend.md](./frontend.md), [action-runs.md](./action-runs.md),
[connector-control.md](./connector-control.md), [v1-spec.md](../v1-spec.md), and the
[reference portal](../../examples/reference-portal/README.md) acceptance scenarios.
