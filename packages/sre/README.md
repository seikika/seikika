# SRE readiness kit

[Define a reliability standard for a service](https://seikika.com/packages/sre/).

This opt-in package gives one service journey a production-readiness
scorecard and a read-only incident brief. It serves the
**operator SDLC** and starts in one repository. The package is the box.
Your existing monitoring, pager, deployment and incident tools own the
measurements and live workflows.

## Adopt

Include a pinned release in your repo portal. Use a relative package
path when trying it from a checkout.

```yaml
include:
  - package: github:seikika/seikika/packages/sre@<tag>
    with:
      service: checkout
      owner: group:checkout
      command:
        - python3
        - ops/readiness.py
        - ops/evidence.json
        - ops/rules.test.yaml
        - --max-drill-age-days
        - "90"
```

Use lowercase letters, digits and hyphens in `service` and
`environment`. The defaults are `production`, `critical: true`, and a
`5m` connector refresh interval. For a second include, choose a distinct
PascalCase `kind` prefix and a distinct service/environment combination.
The same service and environment must appear in the emitted record.

The readiness command runs from the checkout root. It must exit nonzero
if it cannot emit its one readiness record. Derive the flags from tests
and source artifacts, rather than filling in checkboxes. Start with the
[Prometheus example](examples/prometheus/README.md).

| Evidence          | Readiness requirement                                                                                                                                                                                                 |
| ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Identity          | Service, environment, source, observed time and artifact revision                                                                                                                                                     |
| Journey           | Good and eligible events, a fractional SLO target, window and error-budget policy with exception ownership                                                                                                            |
| Paging            | Tested page, ticket, spike and missing-data behavior, a verified route, and a linked runbook                                                                                                                          |
| Recovery          | Verified rollout stop, mitigation and customer-visible recovery, with a current drill artifact. Critical services also exercise dependency loss under peak load and reduced capacity, then verify controlled re-entry |
| Incident response | Named roles, shared timeline, fallback communications and a follow-up policy requiring owners, due dates and verification                                                                                             |

The [fixture messages](tests/fixtures) define the connector NDJSON
shape. Use RFC 3339 timestamps. In `recovery.fresh`, use the drill's
actual observation time and the team's agreed drill cadence. The
connector refresh interval governs collection and is independent of that
cadence. Capture mitigation and backlog clearance separately in the
drill artifact. Scope the incident record to qualifying incidents under
the team's policy.

```sh
seikika validate packages/sre/tests
seikika test packages/sre/tests

# In the adopting repository, review the initial verdict before committing a baseline.
seikika report .seikika --skip checkout-production-sre-health -o failures
seikika report .seikika --skip checkout-production-sre-health --baseline .seikika/results.json --update
seikika report .seikika --skip checkout-production-sre-health --baseline .seikika/results.json
```

A launch reviewer should require a current bronze result or a documented
exception. The ratchet catches degraded controls. Check that the
expected readiness entity exists when using a custom evidence command.

## Incident context

Set `healthCommand` in the served portal only when a read-only adapter
is available. It emits one `health` record with `source`, `revision`,
`observedAt`, `validUntil`, `status`, and `burnRate`. Put source links
for dependencies, recent changes, incidents and dashboards in `context`.
Keep incident details, credentials and customer data in their source
systems.

Use the [incident brief skill](skills/incident-brief/SKILL.md) with the
portal's existing read permissions. An absent or expired health
observation is unknown. Burn is independent of readiness and has no
scorecard rule.

For a pilot, compare this brief with the same dashboards, pager and
runbook used directly in a staged dependency failure. Measure time to
the first correct mitigation decision, unsupported claims, and
independent verification of customer recovery.

[Google SRE Workbook](https://sre.google/workbook/table-of-contents/) ·
[Microsoft post-incident report, public mirror](
  https://www.365fanatic.com/wp-content/uploads/2026/11/postincidentreport-mo1550821.pdf
) · [Seikika package model](../../docs/design/packages.md)

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `freshness` and the maximum age of service observations.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/sre/tests` and inspect the 6 fixture checks.
This check covers SRE observation records. Verify other provider versions separately.
A missing health observation cannot establish availability. Review age and burn independently.
