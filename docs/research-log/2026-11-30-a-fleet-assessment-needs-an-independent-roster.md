---
date: 2026-11-30
pr: 267
commit: b59f6b31a1
---

# A fleet assessment needs an independent roster

On Linux at `e62749a5`, replayed eleven GitLab fleet cases through the source-built CLI, an opt-in report consumer and a native jq check that reads the GitLab observations directly. Native CI and the report consumer agreed with the expected identities, dispositions and exit status in all eleven. The ordinary baseline with `--fail-on-unknown` returned zero for an omitted project and for an equal-count substitution. The same two observations correctly passed when the fixture operator's successor roster transferred the missing project. An allowed exception preserved the observed failure. These results establish what the additional inventory proves. They give no comparative cost or adoption result. [Controls, commands and results](../../experiments/gitlab-fleet-ci/coverage/README.md)

Also ran the existing acceptance path on a disposable GitLab CE 19.6.1 group. Its provisioning account supplied the enrolled IDs and commit pins. Its audit account produced the report. After archiving the empty project, the original roster blocked on missing `project:3`. The successor roster allowed the same report (SHA-256 `25db98f2ec12a3c71efe62afa41ddbd0f276e870a31619af603ca7c1dc0a9359`). This exercises two credentials under one lab operator. An independent reviewer replayed all eleven cases, resolved the selected OSCAL IDs with a separate reader and found false permits in the initial native check for malformed policy. Added negative controls for an empty roster, missing exception decision and invalid expiry. Independent team adoption remains open.

Validated the explicit inventory selection against NIST's OSCAL 1.2.3 assessment-plan JSON Schema using Ajv 8 with formats. Removing required metadata failed validation. A separate jq reader resolved the three selected UUIDs and excluded the fourth locally defined item. The plan stayed valid when one observed project disappeared. The ID comparison detected the loss. The checksum-verified Linux v0.2.1 release passed the three original fleet assertions but its web export omitted the portal identifier and entity revision fields consumed by this opt-in gate. The gate refused that report. [NIST schema release](https://github.com/usnistgov/OSCAL/releases/tag/v1.2.3) · [Issue #214](https://github.com/seikika/seikika/issues/214)
