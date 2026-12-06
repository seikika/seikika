---
date: 2026-11-28
pr: 186
commit: bdf68dd0f6
---

# Assessment workflow skills

- Validated the operator plugin and MCP manifests against the vendored Agent Plugins 1.0.0 schemas. All 44 skills passed the Agent Skills reference validator at commit `83021e2be457`. The updated skills cover contributor attribution and campaign summaries in run manifests. [Assessment replay evidence](../audits/evidence/assessment-improvement-2026-11-28/batch-07/README.md)

- Repeated the Agent Plugins 1.0.0 manifest and MCP schema checks and the Agent Skills reference checks after updating the reviewer handoff procedure. All 44 operator skills passed. [Handoff replay](../audits/evidence/assessment-improvement-2026-11-28/batch-11/README.md)

- Repeated both manifest schema checks and the reference validation of all 44 operator skills after adding the campaign Meets gate. [Gate replay](../audits/evidence/assessment-improvement-2026-11-28/batch-12/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding the gate result to queue output and run manifests. Tested both portable stdio executable forms in the workspace connector. [Gate output replay](../audits/evidence/assessment-improvement-2026-11-28/batch-13/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding recorded assessment authorship to queue rows. [Authorship replay](../audits/evidence/assessment-improvement-2026-11-28/batch-14/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after exposing the original entity on assessment review queue rows. [Independent handoff replay](../audits/evidence/assessment-improvement-2026-11-28/batch-15/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding original briefs to assessment repair queues. Verified the CLI catalog and replayed a passing original assessment with its moved file path. [Original brief replay](../audits/evidence/assessment-improvement-2026-11-28/batch-16/README.md)

- Validated the updated `assess-check` skill with the Agent Skills reference validator and replayed the documented command on four evidence requests. The output included each original brief and retained the handoff controls. [Evidence request replay](../audits/evidence/assessment-improvement-2026-11-28/batch-20/README.md)
