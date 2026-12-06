---
date: 2026-12-03
pr: 344
commit: 837048c004
---

# Standards graphs and the root assessment

D01M8Y571ZWW2ETYM027VJ8N5AX, [design/standards-graph.md](../design/standards-graph.md).

**Sources read** for the determinism grader and graph efficiency:
- GitHub Agentic Workflows: the deterministic-ops pattern page, and `pkg/cli/audit_agentic_analysis.go` for the rule-based `overkill_for_agentic` and `partially_reducible` findings. The docs site was read through its repository's sources.
- SlopSift's docs and rule index.
- TypeSafe's Jev announcement. It is secondary: the model isn't public.
- Open Code Review's rules, path map and delegate skill.
- promptfoo's deterministic assertions.

FrugalGPT is cited from memory.

**Measured:**

| What | Before | After |
|---|---|---|
| Verdicts to re-judge rules and scorecards | 1,148 (`rule-quality`) + 244 (`scorecard-quality`) | 366 (`scorecard-quality`, 6 criteria) |
| The portal's total refresh cost | about 1,700 verdicts | 685 (`meta-portal/within-budget` holds it to 1,000) |
| Rubric criteria a rule could decide, by the new grader | — | 1 (`sdlc-stage-quality/beyond-one-reference`, waived) |
| Root brief (`seikika assess brief portal:seikika`) | — | 7.4 KB, then 15.2 KB with tracks, rubric findings, waivers and campaigns; about 21 s |

**Four independent assessor runs**, two per round:
- the root assessment;
- `rubric-quality` on `portal-quality`.

Their verdicts, costs and the convergence are in design/standards-graph.md §5.3. In short:
- **The root's findings reproduced.** Both root rounds found the same three findings without seeing each other's verdicts: the charter's dissent goal has no scorecard, `sdlc-stage-quality` sits below its layer, and the `release.yml` waivers name no end condition.
- **Cost.** Each run cost about 100k to 130k tokens. The richer brief cut what the assessor read beyond it from about 40k characters to about 26k.
- **The rubric loop.** The rubric-for-rubrics loop on the new root rubric was stopped by rule after one revision. Its round-2 findings are listed in design/standards-graph.md §7.

**Fixed points, checked:**
- Writing the root assessment left `portal:seikika` fresh.
- After the rubric edit, both earlier assessments read as stale, not invalid (`assess check` exit 0).
- Unit tests pin that assessments and rubric text don't change the root hash, and that a waiver does.

**Checks run:**

| Check | Result |
|---|---|
| `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass, except `seikika-api` `confine::a_confined_connector_cannot_read_a_sibling`, which can't hold as root (this container); untouched |
| `seikika validate .seikika`, `seikika test .seikika` | Pass; 199 passed |
| `seikika report … --baseline .seikika/results.json` | No regressions |
| `pnpm verify:package meta-scoring` | Manifest, validate and fixtures pass. Site-build is blocked here because `federation-data.mjs` needs the `wasm32-unknown-unknown` target, which this container lacks |
| `seikika skills check` on `packages/meta-scoring.md` | Gold, no findings |
| `yamark format --check` on the touched YAML | Pass |
