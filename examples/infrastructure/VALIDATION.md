# Infrastructure validation record

On 29 November 2026 we evaluated fourteen infrastructure projects through a local GitLab CE instance, a real runner, the Seikika CLI and served Seikika catalogs. Each row below represents an immutable GitLab candidate. The Studio, Regional and Global reports aggregate two, four and eight independent targets. A fourth report contains the fleet. The organization sizes in the [fixture matrix](README.md) describe ownership arrangements. They are independent of the tested resource count.

## What the gate decided

| Target | Framework | Change and operation | Recovery | GitLab job and merge |
| --- | --- | --- | --- | --- |
| studio-archive | Terraform | gold | pass | 44 · merged |
| studio-logs | CloudFormation | none | fail | 41 · refused |
| regional-ledger | OpenTofu | silver | pass | 45 · refused |
| regional-edge | Helm | gold | skipped | 42 · merged |
| regional-host | Ansible | silver | skipped | 43 · refused |
| global-backup | AWS CDK | silver | fail | 46 · refused |
| global-config | Pulumi | gold | skipped | 47 · merged |
| global-blob | Bicep / ARM | bronze | unknown | 48 · refused |
| global-overlay | Kustomize | none | skipped | 49 · refused |
| global-composition | Crossplane | silver | skipped | 50 · refused |
| global-module | Terragrunt / OpenTofu | gold | pass | 53 · merged |
| regional-puppet | Puppet | gold | skipped | 51 · merged |
| global-chef | Chef Infra (Cinc) | gold | skipped | 52 · merged |
| global-salt | Salt | gold | skipped | 54 · merged |

The test compared the full scorecards from each GitLab job archive with the project's independently generated report. It also read each entity's scorecard level, rules and evidence from the running catalog API for all fourteen projects, the three organizations and the fleet. The acceptance script has explicit expectations for the deliberately good, deficient and unobservable cases. The [machine-readable record](evidence.json) includes GitLab job IDs, revisions, rule outcomes, promotion results and hearing decisions. GitLab links resolve on the disposable lab instance.

## Which decisions were enforced

Each candidate project supplied a CI file that always succeeds. A separate governance project pinned the gate definition and distributed the policy archive. That project's registry also distributed the observer's receipts keyed by candidate project and revision. The required job checked the package digest and used the strict Seikika baseline and unknown-evidence options. The lab selected gold and verified durable recovery as its release floor. GitLab merged seven candidates and refused seven. The two intentionally permissive projects let ordinary actors push directly to the release ref. Their failed merge tests record the limits of that path. Enforcing a production deployment also requires protecting the ref, credentials, inventory and promotion executor.

A second exercise matched the approved merge request to its release commit and fetched the Studio Terraform source from that GitLab revision. With the protection inventory missing, the first promotion attempt returned a refusal and the fresh AWS emulator stayed empty. Supplying the protection inventory allowed the identical saved plan digest to be applied. Only the approved archive bucket appeared. The refused CloudFormation change was absent from its release ref. Both creation and destruction went through one evaluate-before-apply function. OPA identified the protected bucket in the destroy plan. The function withheld the apply and an independent S3 read confirmed the bucket remained. This is one end-to-end promotion example.

## How review changed the standard and the portal

| Exercise | Observation | Change and check |
| --- | --- | --- |
| Technical gate review | A missing baseline could return success without the strict CI option. A candidate-owned job could bypass governance. A binary policy result concealed a second broken resource. | Required CI strict mode, moved the gate into a pinned governance project, added an always-green candidate configuration and exercised per-resource debt in the actual CLI. |
| First blind design critique | Three independent agent readers could identify the lost bytes and the drifted tag. The overview counted one entity twice, announced success with no campaigns, and the entity page placed a successful recovery above the drift that blocked release. Readers could not substantiate the merge decision. | Count unique entities, surface failures on the overview, show the blocking scorecard first and attach the actual GitLab job and merge request. |
| Second blind design critique | Three new readers identified the Studio recovery evidence and Regional tag mismatch. All found the refusal and its provenance. Two completed the steward task in full. One wanted the observation time and scope made more explicit. | Added the target, candidate SHA, recorded merge outcome, job finish time and organization name to the report. Desktop and mobile automation exercises the resulting portal. |
| Independent acceptance review | The reviewer matched fourteen live GitLab decisions with the reports. Azure's data-plane probe passed, but its missing ARM preview still allowed a gold headline. | Added tier-specific evidence requirements. The corrected fixture must display bronze, show unknown preview and recovery, and fail the GitLab gate. |

We also used four Seikika rejection and review cases. Each followed rejection, acknowledgment, a disposition and verification. The gate stayed enforcing throughout. One case rejected duplicate target/environment entries, one exposed growing per-resource policy debt, one limited preview credit to target-aware evidence, and one limited recovery obligations to durable targets. These were local, same-account exercises. The two blind panels used agent reviewers as reader proxies, with three tasks defined before review. They provide qualitative evidence about finding and interpreting a problem. They do not measure human task-completion time.

The downloadable package was unpacked in an empty directory. Its five fixture records passed all 21 Seikika expectations. Six Python tests exercised the adapter and CLI ratchet. Five OPA tests covered valid changes, destructive changes and missing or incomplete inputs. The report UI passed 356 Storybook view checks. Chromium opened both the Studio and Regional reports at 390 and 1280 pixels, found the refusal and evidence links, and reported no horizontal overflow or serious or critical axe violations on the four entity views.

## Independent sign-off

In the original 0.1.0 acceptance run, the independent reviewer retrieved all fourteen GitLab archives, inspected the merge request and release refs and matched candidate revisions, job verdicts and fleet rule outcomes. Embedded HTML data matched the JSON in all eighteen reports. On the rendered Azure entity, the reviewer saw bronze, the two unknown controls, the failed coverage criterion and the refusal from job 34 at both tested widths. The approved release SHA matched the promotion record. The reviewer found no blocker to using these results as evidence for reporting and required merge checks on enrolled targets.

## Whole-system review and 0.2.0 corrections

| Reviewer reproduction | Correction and independent recheck |
| --- | --- |
| The creation plan ran before its OPA check. Missing protection data and a valid plan with no violations could both yield an empty findings list. | The promotion path now requires an explicit allow decision and checks the saved plan digest. The reviewer verified missing protection data, incomplete plans and protected replacements are refused. The same creation plan succeeded only after the missing inventory was supplied. |
| A current receipt stayed green when the expected owner or applicable policy changed at the same candidate commit. | The observer now records the owner, framework, durability commitment and immutable policy revision at measurement time. In a separate adopter checkout, the reviewer reproduced a strict refusal for each changed scope and a pass for a title-only change. Receipts from 0.1 require a fresh observation. |
| The misspelled floor `g0ld` allowed a baseline update to accept a failed release. | The CLI checks floors against the resolved scorecard levels. The reviewer confirmed validation, CI and baseline update reject the typo, and that the rejected update preserves the original baseline bytes. |

The reviewer signed off on all three corrections and independently retrieved GitLab jobs 41–54 and their archives from the 0.2.0 rerun. The candidate, merge request, pipeline and job revisions agreed on every project. Each archive matched the project, organization and fleet scorecards. Seven releases merged and seven stayed open. Azure job 48 retained its bronze rating and the two unobserved checks. The matrix and downloadable reports use the revised CLI and package. Production deployment controls remain the adopter's responsibility.

## Scope of the conclusion

The shared unit of evidence worked across provisioning, Kubernetes admission and host configuration. A successful CloudFormation change set and a matching live configuration coexisted with unrecoverable data. A versioned OpenTofu ledger passed recovery while its ownership tag drifted. A Crossplane definition was admitted while its external resource remained unobserved. Seeing those states independently explains why a release was blocked and who can act on it.

Moto and Azurite exercise selected service behavior. The CDK versioning mismatch describes Moto's CloudFormation implementation. No Azure management plane or Crossplane managed-resource provider ran in this lab. Production IAM, organization-wide inventory completeness, multi-region failures, large-estate throughput and human usability require separate evidence. The package permits operators to add those controls and to name their evidence authorities.
