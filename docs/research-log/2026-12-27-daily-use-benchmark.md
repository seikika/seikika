---
date: 2026-12-27
---

# Daily-use benchmark: an engineering org on Seikika vs Backstage over simulated weeks

*2026-12-27. Lived-experience benchmark, reported not scored. Effort-branch build
(head **939ef1b4**, the 0.20.0 candidate, reports `seikika 0.19.0`) vs the round-4 Backstage install
(v1.58.0). The deterministic browser/API channel and the two MCP-friction probes were run on
939ef1b4; the agent channel ran on the prior effort head 762276a7 (both report 0.19.0), and both
frictions were re-confirmed on 939ef1b4 by direct probe. Harness:
`experiments/backstage-compare/dailyuse_*.py` + `portal-dailyuse/`. Raw data:
`/mnt/project-files/backstage-effort/dailyuse-939/` (939ef1b4) and `.../dailyuse/` (762276a7 + agents).*

## What this measures

Not cold-start throughput (the perf rounds cover that) but whether the two products **keep answering
an engineering org's everyday questions correctly as the org changes**, and how much work it takes a
person (through the UI's read API) or an agent (through the product's agent surface) to get each
answer. One synthetic org is evolved over four weekly snapshots and both products ingest each one:

| Week | Event | Effect |
|---|---|---|
| 0 | baseline | 12 teams, 48 people, 8 systems, 60 components (owner / system / lifecycle) |
| 1 | **reorg** | team g11 dissolved → systems + most components move to g3/g7, its people to g3; **one component (c59) is left pointing at the dissolved team on purpose** |
| 2 | **churn** | a new squad (g2) ships 10 components in a new system; 8 components retire (deleted); more are deprecated → 62 components |
| 3 | **access change** | six people change teams (→ g5); c59's dangling owner repaired |

Five roles ask realistic questions each week — new joiner, service owner, on-call, platform
engineer, security reviewer (23 tasks/week). **Every answer is computed from the org model**
(`dailyuse_truth.py`), so the grader never trusts a product to describe itself. Two channels:

- **Browser/API** (`dailyuse.py`): the read API that backs each UI (Seikika `/v1/entities`, Backstage
  `/api/catalog`). Deterministic; measures correctness, latency and effort (HTTP calls).
- **Agent** (`dailyuse_agent.py` + spawned coding agents): a fresh agent plays each role and answers
  through the product's **agent surface** — Seikika's **MCP** endpoint (`/mcp`, 27 tools), Backstage's
  **catalog REST API** (its agents' surface today; Backstage has no mature MCP). Measures correctness,
  effort (tool/API calls) and the friction the agent hit.

## Result, plainly

**On correctness the two products are even, through every weekly change. The differences are speed
(Seikika) and a few agent-surface paper-cuts (Seikika).**

### Browser/API channel — both arms × 4 weeks (22 gradable tasks/week)

| | correctness | median latency | p95 latency | effort (calls) |
|---|---|---|---|---|
| **Seikika** | **88/88** | **1.0 ms** | 3.2 ms | 120 |
| **Backstage** | **88/88** | 2.7 ms | 8.9 ms | 120 |

Both answer every catalog question correctly across the reorg, the churn and the access change —
including the deliberately retired components (both return HTTP 404 for a deleted entity) and the
deliberate orphan c59 (both faithfully report its dangling `g11` owner, and both can list it as an
orphan by cross-checking the group list). **Effort is tied at 120 calls** once each question is
answered the product's natural way. **Seikika is ~2.6× faster per read** (median 1.0 vs 2.7 ms;
p95 3.2 vs 8.9), consistent in every role — a compiled Rust server with a per-snapshot decision
cache against a Node server doing per-request DB work. (The prior effort head 762276a7 measured the
same within noise: 1.1 vs 2.85 ms, p95 3.9 vs 10.6.)

### Agent channel — five role A/B pairs on the churned week 2

| | correctness | agent calls to answer |
|---|---|---|
| **Seikika (MCP)** | **22/22** | 22 |
| **Backstage (REST)** | **22/22** | 19 |

Both agent surfaces let a fresh agent complete every role's tasks correctly, including the orphan and
the retired component. Per-role calls (Seikika / Backstage): new joiner 7/4, service owner 3/3,
on-call 5/5, platform engineer 3/5, security reviewer 4/2. Seikika's `query` tool (CEL filter +
chosen fields) answers estate-wide questions in a single call (platform engineer 3 vs 5); the two
places Seikika cost an agent extra calls are the frictions below.

## Wins and losses (published as written)

**Seikika wins**
- ~2.6× faster per read on every role, warm.
- One MCP `query` returns all matching entities with the fields asked for, so estate-wide
  aggregation (counts, top owner, deprecated total, orphans) takes fewer agent calls than Backstage's
  list-then-inspect.

**Tie**
- Correctness, everywhere, through every weekly change.
- Retiring a component (delete) propagates in both (404 after).
- A dangling owner (orphan) is reported faithfully by both and discoverable by both.

**Seikika losses (agent-surface friction, both small, both reproducible)**
1. **`owner_of` MCP tool misleads on the common case.** It is the obviously-named tool for "who owns
   X", and an agent reaches for it first, but for a component whose ownership is the standard `owner`
   ref it returns `not-found (404): Component has no field ownership` — even with the correct `id`
   argument. `owner_of` answers CODEOWNERS-style `ownership` evidence, a different concept; the error
   reads as "this entity doesn't exist" and doesn't redirect the agent to `get`/`query` on `owner`.
   Cost the new-joiner agent 3 wasted calls and a wrong first impression. (Verified by direct probe,
   not just the agent's report.)
2. **User entity doesn't surface `memberOf`.** "Which teams is person p0 on?" is answered on Backstage
   directly from the user's `memberOf` relations (1 call); on Seikika the reserved `User` kind did not
   expose the mapped `memberOf` field, so the agent had to reverse-look-up from the group side
   (`query` groups where `"p0" in entity.members`). Both correct; Seikika's path is less direct.

**Backstage**
- No agent friction of note: filtered `by-query`, `by-name` and `relations` answered every role
  cleanly. Its cost is latency, not correctness or clarity.

## Caveats (what this does and does not show)

- One 4-vCPU box, localhost, warm. Latency is relative, not production SLOs.
- Both channels authenticate with a full-access token, so this measures whether the product can
  *answer*, not per-user authorization. A per-user ReBAC detail-visibility task (`can_view_details`)
  is generated but is **Seikika-only** here — the bench Backstage has no per-user permission policy
  wired — so it is left out of the scored tallies and noted as a documented difference, not a rigged
  row. A fair permissions A/B needs Backstage's permission plugin + a policy (a Round-2 item; the
  sign-in/permissions thread owns auth).
- The agent channel ran on **week 2** (the churned state, the hardest) for all five roles; the other
  weeks were run on the deterministic channel only.
- Surfaces differ by product on purpose: Seikika agent = MCP (its headline agent feature), Backstage
  agent = catalog REST API (its agents' real surface today). Stated so the comparison is read for what
  it is.
- Reported, not scored. Build of record is effort head 939ef1b4 (the 0.20.0 candidate); it does not
  move `.seikika/comparisons/` or the ratchet. The scored confirming run still waits for the first
  release containing PR #833.

## Faults filed

Both frictions above were sent to the production-grade thread (they are agent-DX paper-cuts in
Seikika's own MCP, not Backstage gaps). Neither is a blocker; both would make an agent's first
minutes on Seikika smoother.

## Reproduce

```
# build the arm (effort head); bring up Postgres 16 on :54350 (see prepare.sh)
python3 dailyuse_gen.py /tmp/bc/catalogs/dailyuse            # the 4 weekly snapshots
for w in 0 1 2 3; do python3 dailyuse_truth.py .../week$w .../week$w/tasks.json; done
export SEIKIKA=.../effort-762276a7/seikika SEIKIKA_OPENFGA_BIN=.../openfga
for arm in seikika backstage; do for w in 0 1 2 3; do
  python3 dailyuse.py $arm /tmp/bc/catalogs/dailyuse/week$w out/$arm-week$w.json   # NO -I: imports measure
done; done
# agent channel: dailyuse_agent.py serve <arm> <week> <port>, then a role agent queries it, then
# dailyuse_agent.py grade <week> <answers.json>
```
