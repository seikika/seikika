# Seikika project assessment, 2026-11-30

**Pilot the repository checks. Hold off on using the shared portal as the authority for production permissions or consequential actions.** Seikika gives teams a way to package a standard, test it on examples, apply it across repositories, and explain why a change failed. The portal can acknowledge a snapshot or action before the data, permissions, and execution record agree.

This is a frozen review of [commit 6853ef96][revision], covering the repository CLI, packages, Rust services, portal and report UI, operator guidance, evidence catalog, and comparative experiments. The findings and test results refer to that revision. Subsequent work belongs in the linked issues or a new dated assessment.

## Findings that affect adoption

1. **High — publication can advance after permission synchronization fails.** Postgres publication and OpenFGA synchronization errors are logged, then the process installs the new snapshot in memory. The loop normally retries when the input version changes. A membership removal can appear in catalog data while permission checks still consult older relationships. Keep the last coherent snapshot, retry without requiring another input write, and test revocation across failure and recovery. This finding comes from source inspection. [Publication and loop][state]
2. **High — concurrent writes can defeat read-your-writes.** The store allocates sequence numbers inside transactions and reads the maximum committed version as its watermark. If version 11 commits while 10 is still open, snapshot 11 can omit the contents of 10. Committing 10 leaves the maximum unchanged. A reader waiting for 10 can get a snapshot missing its write until another change triggers publication. Use a commit-ordered watermark and test transactions that finish out of order. This finding comes from source inspection. [Postgres store][pg] · [Reader and publisher][state]
3. **High — shared identity configuration can fail permissively.** An authenticated email without an exact catalog match falls back to its local part. JWT audience validation turns off when the audience is unset. A manifest without an authorization model gives authenticated callers administrator status. Require explicit shared identity mapping and expected issuer and audience for shared JWT deployments. Give unrestricted access its own explicit deployment setting. These are source and documentation findings. [Identity mapping][access] · [JWT verification][authn] · [Operator guidance][access-guide]
4. **High for consequential actions — a successful response can outlive its audit record.** Run updates and spent confirmations enter a process-local queue. A writer persists them later and logs failures. Other replicas do not see that state live. A clean restart passed acceptance. Crash recovery still needs a durable transition and confirmation before dispatch, an idempotency key for the effect, and a way to reconcile interrupted work. The implementation contract acknowledges the durability gap. [Run state and writer][actions] · [Milestone contract][spec]
5. **Medium — a passing gate can contain a new finding.** In a fresh repository, replacing one baselined broken link with another in the same README produced a successful CI exit and `baseline: matches`. This is the intended count-based policy. It works for a team limiting backlog size. A team promising to prevent every newly introduced finding needs identity-based comparison for rules with stable identities. Make the distinction clear at adoption. [Comparison logic][report] · [Ratchet design][ratchets]
6. **Medium — the supplied lag alert can flag a healthy idle portal.** The gauge measures time since publication. Publication is driven by changed inputs. A fully caught-up catalog can cross the alert threshold through inactivity. Keep age as a diagnostic and page on unprocessed input age or publication failure. The alert is labeled as a stub. [Gauge calculation][state] · [Alert][alert]

## Where Seikika earns its complexity

**Repository checks.** In a fresh directory, the default quickstart created a baseline, detected a broken link with exit code 1 and the missing target, and passed against the original baseline after repair. The larger payoff comes when multiple repositories need the same tested policy and a maintainer can explain the failure using the original tool's evidence. Fourteen first-party package directories and their test portals give authors examples. [Quickstart][start] · [Packages][packages]

**Governed actions.** Acceptance exercised preview, independent approval, a landed Git change, and verification of the observed result. It also covered rejection, competing approvals, federation, and clean restart. In the project's held-out add-notice benchmark, all twelve runs passed. Seikika required 241 lines of adopter-maintained code, GitHub Actions 1,330, Backstage 1,882, and the custom implementation 952. The platform itself is excluded from those counts. The study discloses that Seikika's task skill was tuned across earlier rounds. [Acceptance][m5] · [Four-way study][ab]

**Catalog reads.** At 10,000 entities, the corrected Backstage comparison reported median loaded memory of 166 MB for Seikika and 806 MB for Backstage. Filtered-list p95 was 6.59 ms and 59.06 ms respectively. The team discovered that earlier Backstage runs returned empty lists and added a result-equivalence check. The revised results describe particular configurations and a largely warm read workload on one VM. Revocation, recovery, and sustained ingestion require other measurements. [Measurements and corrections][backstage]

## Limits of the evidence

**Agent productivity.** The standards rerun reached equal correctness at 510k tokens for Seikika and 445k for the alternative. The tool-integration benchmark reduced glue from 341 to 306 lines while consuming 11% more tokens. General gate repair ended inconclusively against reviewdog. A narrower pin-repair trial showed less output read. In benchmark authoring, zero of three authors in either arm produced a benchmark that graded every held-out target correctly. Publishing these losses helps users choose by task. A broad productivity advantage remains unproven. [Standards][standards] · [Integration][box] · [Gate repair][gate] · [Pin repair][pin] · [Authoring][authoring]

**Public standards catalog.** I ran the scorer over all 110 entries. Of 880 possible dimensions, 334 were recorded as verified, three explicitly unknown, one contrary, and 542 had no recorded assessment. The scorer treats missing evidence as unknown. A low aggregate score can reflect how far the editors have investigated. For an adoption decision, inspect a directly relevant downstream fixture before relying on a small point difference between tools. [Catalog data][catalog] · [Evidence handling][collector] · [Rubric][rubric]

**Maintenance and adoption.** The checkout included 19 Rust crates, a frontend build for the embedded assets, separate connectors, a package system, an operator plugin, and extensive decision and benchmark infrastructure. On a cold cache, the default GitHub Action can install frontend dependencies, build the UI, and compile the Rust tools when no binary version is supplied. There is stronger evidence for what a fresh agent can achieve on a fork than for what an independent team will keep running and upgrade. The longitudinal assessment-improvement benchmark was blocked at the assessed revision. [Action defaults and build][action-ci] · [Study status][longitudinal]

## Alternatives by team need

| Team need | Choice at the assessed revision |
| --- | --- |
| Actionable PR feedback in one repository | Start with native linters and **reviewdog** for changed-line feedback. Seikika becomes easier to justify when shared baselines, reusable packages, or cross-repository evidence become recurring work. [reviewdog](https://github.com/reviewdog/reviewdog) · [Gate-repair study][gate] |
| Policies over Kubernetes, Terraform, or other structured configuration | Start with **Conftest/OPA** when the input configuration contains the information for the decision. It supports policy tests and sharing. Consider Seikika when ownership, external observations, exceptions, or change against a baseline also matter. [Conftest](https://www.conftest.dev/) |
| A self-hosted developer homepage with discovery, docs, templates, and plugins | Choose **Backstage** when those capabilities drive adoption. Seikika has a smaller measured read footprint and can apply standards locally and centrally. An existing Backstage team can pilot repository checks alongside it. [Backstage catalog](https://backstage.io/docs/features/software-catalog/) · [Capability comparison][backstage] |
| A managed portal with scorecards, integrations, and self-service | Evaluate **Port** first when buying the operating layer is the goal. It offers scorecards, action approvals, integrations, and MCP. Seikika merits consideration when local Git-owned evaluation and hosting control are requirements. The comparison used documented capabilities. Live tenant performance and commercial quotes were outside the review. [Port documentation](https://docs.port.io/governance/standards-and-compliance/overview/) |
| Many repositories need the same approved change, and each must prove it landed | **Pilot Seikika.** This is the clearest measured reduction in adopter work. For critical writes, keep execution in an established durable CI system and use Seikika for policy, preview, and verification until crash recovery and replica coordination are demonstrated. [Action benchmark][ab] · [Persistence][actions] |

## Priorities

1. **Make the shared portal trustworthy under failure.** Establish commit-ordered snapshots, coherent permission publication, explicit shared identity configuration, and durable action transitions. Exercise out-of-order commits, failed permission sync, interruption around an external effect, and two replicas handling the same confirmation. [Issue 257](https://github.com/seikika/seikika/issues/257)
2. **Prove that independent teams keep the repository product.** Give teams a released binary and one package for an existing problem. Compare with their current CI. Track setup and maintenance effort, useful findings, unwelcome gates, upgrade experience, and the voluntary retention decision. [Issue 258](https://github.com/seikika/seikika/issues/258)
3. **Lead with a demonstrable workflow.** Show how to share a tested standard across repositories, explain a regression, and verify an approved change landed. Give that example precedence over catalog breadth, aggregate scores, and general agent-productivity claims. [Issue 259](https://github.com/seikika/seikika/issues/259)

## Verification and limits

At the assessed revision, the locked Rust workspace built, and `cargo test --workspace --locked --offline --no-fail-fast` reported 449 passing tests. The embedded UI and report builds, frontend type checks, package checks, module-boundary check, and Python reference checks passed. The reference CLI passed 23 fixture expectations and its OpenFGA model checks. Federated-action acceptance passed after removing an inherited log filter that suppressed the info-level message the harness expects. The fresh-directory quickstart, equal-count substitution, and catalog scoring were exercised directly. The tracked checkout remained clean.

The Postgres milestone suites, hosted deployment, browser UX flows, and comparative performance benchmarks were not independently rerun. The concurrency and publication findings are implementation analysis. The benchmark numbers are the project's published results.

[revision]: https://github.com/seikika/seikika/tree/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b
[state]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-api/src/state.rs
[pg]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-store/src/pg.rs
[access]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-api/src/access.rs
[authn]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-authz/src/authn.rs
[access-guide]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/npm/site/src/content/docs/operators/access.md
[actions]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-api/src/actions.rs
[spec]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/docs/v1-spec.md
[report]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/crates/seikika-cli/src/report.rs
[ratchets]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/docs/design/ratchets.md
[alert]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/ops/alerts/snapshot-lag.yaml
[start]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/npm/site/src/content/docs/start/quickstart.md
[packages]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/packages/README.md
[m5]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/scripts/m5-acceptance.sh
[ab]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/experiments/actions-ab/README.md
[backstage]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/experiments/backstage-compare/RESULTS.md
[standards]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/standards-ab-rerun.yaml
[box]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/box-ab.yaml
[gate]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/gate-repair-ab.yaml
[pin]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/pin-repair-ab.yaml
[authoring]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/benchmark-authoring.yaml
[catalog]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/sites/good-standard-bad-standard/src/data/standards.json
[collector]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/sites/good-standard-bad-standard/scoring/evidence.mjs
[rubric]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/sites/good-standard-bad-standard/scoring/rubric.json
[action-ci]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/actions/report/action.yml
[longitudinal]: https://github.com/seikika/seikika/blob/6853ef9602104ba1b4d65415d164b1cc0bb0bd1b/.seikika/benchmarks/assessment-improvement-ab.yaml
