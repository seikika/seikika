# Who hears a challenge to the standard for standards?

*Status: Implemented and rehearsed against the local CLI and served decision transports.*

## Sources

Seikika issue #211 challenged a pinned passage in AGENTS.md that required per-file preflight. Its author accepted the discovery goal, proposed an equivalent-evidence route and described a missing-subject control. The author had to assemble the hearing manually because the prose had no scorecard or rule name. This is evidence of an intake gap. Whether mandatory preflight improves routine edits remains a question for the hearing. [Challenge, evidence and proposed experiment](https://github.com/seikika/seikika/issues/211)

| Governance precedent | What its mechanism does | Consequence for Seikika |
| --- | --- | --- |
| IETF standards process | RFC 2026 §§6.5.1–4 distinguishes technical disagreement, process failure and a claim that the procedure itself is inadequate. Appeals specify the facts and earlier attempts at resolution. RFC 8789 is a concrete revision of the standards-making process itself. | Identify the governing text or convention and the particular definition or adoption decision it affected. A challenge can start before anyone has made an appealable ruling. [RFC 2026](https://www.rfc-editor.org/rfc/rfc2026#section-6.5) · [RFC 8789](https://www.rfc-editor.org/rfc/rfc8789) |
| W3C formal objections | Any individual can register a substantive objection. The record identifies the decision, arguments and proposed remedy. Mediation can precede a Council hearing and the resolution is recorded. Disclosure follows the visibility of the proceeding. | Give an agent a low-dependency intake path. Supply a shareable hearing draft and leave private evidence at the origin. Ask the steward for a reasoned disposition. [W3C Process §§5.5–5.6](https://www.w3.org/policies/process/#FormalObjection) |
| Debian project governance | Individual developers have authority over their own work. The Technical Committee can resolve overlapping jurisdiction and override a developer under a higher voting threshold. General resolutions can change foundational rules. The init-systems resolution illustrates a project-level decision that affects individual package choices. | Route a defect in the package default to the package author and a defect in the local adoption requirement to the operator. Name both when both decisions are disputed. [Constitution §§3–6](https://www.debian.org/devel/constitution) · [Init systems resolution](https://www.debian.org/vote/2019/vote_002) |
| Python governance | The steering council can delegate and accept PEPs. Changes to PEP 13 itself follow its specified amendment mechanism. Conflicted council members must abstain on a vote. | Naming a steward identifies the hearing destination. Authority to decide and authority to review an appeal come from the charter. [PEP 13](https://peps.python.org/pep-0013/#powers) |
| Azure Policy exemptions | An exemption refers to an assignment and can identify individual policy definitions. It distinguishes mitigation by another means from a waiver and can carry an expiry. | Keep the requested equivalent control, local enforcement decision and upstream revision separately observable. Reuse the existing expiring hold on an exact executable assignment. [Azure Policy exemption structure](https://learn.microsoft.com/en-us/azure/governance/policy/concepts/exemption-structure) |
| HCP Terraform policy sets | Enforcement depends on policy engine, set configuration and delegated override permissions. A run records policy results even when an authorized operator allows it to proceed. | Let the adopter keep its enforcement charter while the upstream issuer hears the challenge. Escalating the hearing grants no run override. [Policy sets and overrides](https://developer.hashicorp.com/terraform/cloud-docs/policy-enforcement/manage-policy-sets) |

These sources describe decision rights and deployed mechanisms. They do not measure the productivity or fairness of Seikika hearings. The first evaluation is whether cases reach the right steward, retain their evidence and preserve the adopter's enforcement authority.

## Proposed protocol

Use one existing rebellion journal per adopter and disputed assignment. A meta assignment binds the issuer, governing requirement and immutable revision to the affected definition or adoption decision and its own revision. For a challenge to the decision to adopt Seikika itself, name the adoption record as the affected subject. For a validator or convention, use the diagnostic, specification anchor or source location as the requirement. For a package default and a local tightening, open two linked hearings if both decisions need changing.

| Who can change the disputed requirement? | Steward role | Typical destination |
| --- | --- | --- |
| Seikika project owns the convention or framework behavior | maintainer | Project issue tracker |
| Portal chose the requirement, tightening or adoption mandate | operator | Adopting or issuing portal's steward queue |
| Published package defines the default or authoring requirement | package-author | Publisher's issue tracker or private queue |

The charter names the destination and delegates authenticated principals. The agent can file, reject for its adopter when delegated, and prepare a draft for the steward. Sending the draft requires an authorized communication channel. Redact both identifiers and narrative for that audience before delivery. Record the hearing response at the origin using the existing acknowledge, disposition, appeal and verification events. An overdue or decided hearing can be appealed to the independent appeal owner. A child can challenge the parent that issued a requirement. Siblings decide their own stance. Publication of a fix and an adopter's verification of that fix are separate events.

Meta hearings have no executable gate of their own. Where a temporary local hold is needed, bind the actual rule digest and exact entity in an ordinary assignment and use its delegated gate owner and expiry. This also works when the governing requirement is prose. An issue filed outside Seikika is a request for a hearing until a steward registers it in the authorized ledger.

Evaluate routing accuracy by issuer, time to acknowledgement, time to disposition and verified successor adoption. Compare an original counterexample with an independently selected valid control. Report missing and stale adopters separately when interpreting federation totals. No delivery receipt or downstream adoption follows from creating a draft.

## Run a hearing from challenge to adopter verification

| Step | Who acts | Evidence to leave for the next person |
| --- | --- | --- |
| State the disputed claim | Filer | Pin the governing text and the affected practice separately. Name the decision someone made with that evidence, its consequence, and a credible case in which the existing rule works. |
| Reproduce the consequence | Adopter or reviewer | Run the actual consumer on one valid case and one counterexample. Keep the original report, exact command, revisions and exit statuses. Where a standard promises coverage, obtain the expected identities from another source. |
| Hear the narrow question | Authorized steward | Record retain, narrow, revise or retire and the reason. Name the successor revision or the evidence that would reopen the case. Route local adoption policy to its operator. Ask the upstream issuer separately for a change to a shared default. |
| Verify at the origin | Independent adopter | Try the original counterexample and a valid control against the successor. Record what the user can now decide, the effective local gate and any residual failure. Link the verification before closing the hearing. |
| Test transfer | A second operator | Use that team's own scope, authority and existing CI on one real change. Capture the native result, Seikika result, any additional steps and the operator's retain or remove decision. Leave transfer open until that operator responds. |

**A closed hearing.** In #211 a contributor challenged universal per-file preflight while supporting policy discovery. The steward narrowed the requirement. A different adopter checked a routine two-file edit without preflight, an over-limit negative control, and a new path with overlapping obligations. The adopter recorded the results before the steward closed the case. The cost comparison and missing-subject defect each kept their own issue. [Ruling](https://github.com/seikika/seikika/issues/211#issuecomment-7258975751) · [Adopter verification](https://github.com/seikika/seikika/issues/211#issuecomment-7265825653) · [Closure](https://github.com/seikika/seikika/issues/211#issuecomment-7265841940)

**An open hearing.** In the fleet example, losing a project and transferring it out of scope produce the same two observed projects. A separately approved inventory lets the operator distinguish those decisions. Use the replay and its raw evidence to decide whether this check belongs in the adopting team's CI. The steward still owns any change to the framework's default gate. [Fleet replay and operator handoff](../../experiments/gitlab-fleet-ci/coverage/README.md) · [Issue #214](https://github.com/seikika/seikika/issues/214)
