# Daily-use benchmark — Round 2 pre-registration (rules set before the run)

*2026-12-27. Round 1 (`docs/research-log/2026-12-27-daily-use-benchmark.md`) found the two products
even on catalog-knowledge correctness (88/88 each), so it can't separate them there. Round 2 moves to
the work that can: **people signed in as themselves with different access, tasks that change
something, incidents that need several sources, and real use of the portal pages in a browser.** These
rules and bars are fixed before any Round-2 number is taken. Reported, not scored; does not move
`.seikika/comparisons/` or the ratchet. Build of record: the 0.20.0 candidate (effort head on
`claude/project-thread-yg2tk3`).*

## Org and personas (same evolving org as Round 1, plus signed-in identities)

Three personas exercise access, drawn from the Round-1 org:
- **admin** — a platform person with portal-admin rights (sees everything).
- **owner-member** — `p3`, a member of team `g3` (owns some components).
- **outsider** — `p20`, a member of a team that owns none of the components under test.

## The four channels and their pre-registered bars

### R2-A. Per-user access (signed in as yourself)
Each persona asks for the **owner-only details** of a component their team owns and of one it does
not. Ground truth: a persona may see owner-only details of a component iff they are a member of its
owning team (or an admin). Surfaces: **Seikika** issues a per-user token (`seikika token create
--user user:pX`) or uses `--as user:pX` on loopback — the OpenFGA model enforces `can_view_details =
member from owner or admin from portal`. **Backstage** needs its permission framework with a policy
that restricts the owner-only read to owners; the bench Backstage has no such policy yet, so this
channel first wires one (reusing the sign-in/permissions thread's work) or, failing that, reports
Seikika's enforcement as demonstrated and Backstage's bench as *policy-not-wired* — stated plainly,
not scored as a win.
- **Bar:** the product must ALLOW the owner/admin and DENY the outsider on ≥95% of probes, through a
  weekly access change (a persona who changes teams loses/gains access). Report every divergence.

### R2-B. Tasks that change something (request / approve / change ownership)
An agent performs a **write** through each product's action surface and the change is verified by a
follow-up read. Tasks: (1) change a component's owner from one team to another; (2) a
request-then-approve flow (request access / a scaffolded change). Surfaces: **Seikika** M5
self-service actions (`run_action` over MCP / `seikika run`); the portal must define the action.
**Backstage** scaffolder software templates / catalog actions. 
- **Bar:** the agent completes the change through the product's own action surface, a postcondition
  read confirms it took effect, and an unauthorized persona is refused the same action. Record
  success, effort (calls/steps), and friction. If either product cannot express a task, say so rather
  than drop it silently.

### R2-C. Incident needing several sources
One compound question an on-call engineer actually asks: *"Component cX is erroring — who owns it,
what system is it in, which other components share that system, and who on the owning team can be
paged?"* Answered by chaining entity reads, a system listing, and group membership. Ground truth
computed from the org model.
- **Bar:** both products return the complete, correct picture; the comparison is **effort** (how many
  calls / how much navigation to assemble it) and whether a single tool (Seikika `graph` /
  `entity_view`) collapses the chain.

### R2-D. Real portal pages in a browser
Drive each product's **web UI** with Playwright (pre-installed): open a component page and read the
owner / system / lifecycle it renders; open a team page and read its members; confirm the page shows
the correct **current** state after a weekly change. Not pixel diffing — reading the rendered facts a
person would see.
- **Bar:** the fact a person needs is present and correct on the rendered page for both products;
  report page-load time and any fact the UI omits or shows stale. Feasibility gate: the bench
  Backstage must serve a browsable frontend (confirm before claiming a result; if it serves backend
  only, say so and compare Seikika's UI against Backstage's documented UI instead of faking it).

## Fairness and surfaces (stated up front)
- Per product, each channel uses that product's **real** surface for the job: Seikika — per-user
  tokens + OpenFGA, M5 actions, MCP `graph`, the embedded UI; Backstage — permission framework,
  scaffolder, catalog API + relations, its frontend. Where a product's bench deployment lacks a
  capability the other has wired (e.g. a Backstage permission policy), that is reported as a
  deployment gap, never scored as a product win.
- Agents run **two at a time** (pacing). Every answer/outcome is graded against the org model or a
  postcondition read, never against the product's self-description.
- Each channel names what it does **not** show (single box, warm, bench deployment choices).

## Build order (incremental, WIP pushed as it goes)
1. R2-A per-user access (Seikika side is ready today; wire/booorrow a Backstage policy).
2. R2-C incident multi-source (reuses the Round-1 harness).
3. R2-B change actions (needs an action/template defined on each side).
4. R2-D browser (needs the frontends served + Playwright flows).

Any channel that can't be made fair in this bench is reported as such, not quietly dropped.
