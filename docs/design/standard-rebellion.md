# A portal's right to reject a standard

*Status: Implemented and exercised in independent agent trials, 28 November 2026.*

Give every affected portal a durable way to say “we reject this requirement, for this scope, for this reason.” The declaration belongs to the portal. The source owes it a hearing where Seikika governs the source. Acting on it locally requires the authority to decide how the requirement applies. One credible counterexample can justify changing a standard used by hundreds of teams.

This is a design for the Seikika box. It carries decisions, preserves findings and reports what happened. It starts at the repository or team that encounters a defect and reaches the organization that can fix it. Operators govern adoption, users and their agents surface defects, package authors revise shared standards, and maintainers own the protocol. The [governance decision](../decisions/D01M8HE3BTB45Z4K0F0MH2SG20Q.md) establishes the protocol. See the [operator guide](../../npm/site/src/content/docs/operators/standards.md) and `seikika rebellion --help`. The [simulation](../../experiments/rebellion-ab/README.md) records how agents use them.

## 1. What qualifies

Ask the adopter: **“If we gave you sufficient time to implement this requirement as written, would you still reject it here?”** A yes, an identified requirement and a stated defect establish intent. Filing can precede rollout, follow a failure, or challenge a passing standard that creates waste. A useful report can come from one practitioner before they have a replacement or a complete reproduction.

| What the team says | What the portal records |
|---|---|
| “We agree with the requirement and will migrate after the release.” | Adoption deferred, with owner and next milestone. |
| “We accept the rule. Please excuse this generated file.” | Existing entity-level waiver process. |
| “The rule demands editing generated output. The next build discards the edit. We reject its application to generated files.” | Rebellion against the applicability of this revision, with affected scope. |
| “Implementation costs us three engineer-weeks per release and delivers no additional coverage over our existing check.” | Rebellion on proportionality grounds. Test the cost estimate and claimed equivalence. |
| “The collector missed a run. We still accept the requirement.” | Collection defect. Track unavailable evidence and retry. |
| No declaration, even with an overdue migration or repeated failure | Observed rollout or evaluation status. Intent is unknown. |

Offer reason codes for invalid premise, incorrect test or threshold, disproportionate burden, prescriptive method with an equivalent alternative, conflicting obligations, wrong scope, harmful outcome and other. Preserve free text and uncertainty. “Too hard” deserves investigation when the method itself is unreasonable. A resource shortage with a commitment to implement goes through rollout planning.

## 2. What the research supports

| Evidence | Design consequence |
|---|---|
| Edmondson's field study of 51 teams in one manufacturing company found an association between psychological safety and team learning. Detert and Burris found that perceived managerial openness predicted improvement-oriented employee voice, with perceived psychological safety mediating the relationship. These are studies of people in organizations. [1, 2] | Make the response observable. The owner acknowledges the concrete objection, records what they tried and explains the decision. Give human sponsors a confidential route when the author controls their performance review. |
| Scott's Radical Candor is a management practice for soliciting criticism, listening and challenging directly while caring about the person. It supplies a conversational discipline. [3] | Ask what outcome the author intended, state precisely who pays the cost or bears the risk, and invite correction. An agent can furnish evidence and credit the author’s intent. Accountability for how colleagues are treated belongs to people. |
| Hirschman's distinction between exit and voice explains why silently removing a dependency deprives its producer of information. Ostrom's research on polycentric governance describes affected participants helping change rules and accessible ways to resolve conflicts across levels. The empirical setting includes common-pool resources. [4, 5] | Let a consumer declare rejection while retaining the relationship and a route back to adoption. Put local scope decisions close to affected teams. Give actors who bear cross-portal costs standing at appeal. |
| The IETF's account of rough consensus makes the substance of outstanding objections central. NASA's documented dissent procedure preserves agreed facts, differing positions and recommendations, with escalation beyond the original decision maker. These are institutional precedents. [6, 7] | Require a reasoned disposition for each material objection. Related complaints can share evidence. A majority cannot dispose of a counterexample by counting supporters, and a single filer cannot retire a standard across the fleet. |

The transfer to autonomous agents is a design inference. Human voice research gives grounds to protect the operator who delegates to an agent. It offers no empirical rejection-rate target, optimal review deadline, or evidence that an agent's confidence score predicts a defect. Test those assumptions in portal work.

## 3. Who can decide

Adopt this charter before enabling enforcement effects. Each assigned requirement identifies an adopter, source steward, local decision owner, appeal authority, and delegation policy. The steward is accountable for answering even when the original author was an agent or has left.

| Source encountered by adopter | Who receives the case | Where a decision takes effect |
|---|---|---|
| Portal's own manifest, included fragment, generated or agent-authored rule | Local rule steward. Use a different reviewer when the author and adopter are the same person. | Local application immediately under delegated authority. Change the definition by the ordinary manifest review. |
| First-party or third-party package, preset or transitive include | Operator who selected the dependency owns the response. They can send a redacted case upstream with authorization. | Local binding. Publisher retains control over the package. An unreachable publisher cannot prevent a local decision. |
| Parent, peer or multiple federated paths | Steward of the assignment and originating rule owner. Preserve every delivery path. | A child can refuse within its delegation. A sibling or parent needs its own decision to change its enforcement. |
| External benchmark, vendor or binding obligation represented in the portal | Local sponsor and the authority accountable for interpreting the obligation | Distinguish the external clause, the organization's interpretation and its executable check. Local authority may replace a faulty check while the underlying obligation continues. |

A portal should grant a scoped right to refuse ordinary engineering standards by default. Any reservation of authority should name the affected requirement, the shared dependency or obligation, and who can grant relief. Give adjacent consumers standing when a change affects a shared interface. A steward cannot retroactively reserve a requirement to undo an inconvenient case without a new, visible policy decision.

An authenticated affected human or agent can file evidence. A principal explicitly delegated to speak for the adopter can declare rejection without the author's permission. Only a principal delegated local enforcement authority can suspend a gate. One agent can hold both delegations for a defined team, rule class and scope. A read-only agent's filing is a challenge pending adoption by the team. A reserved gate continues to enforce even when the team formally rejects the rule. Show both facts. Use the existing authorization boundary on every write, record the principal and delegator, and send an appeal to an owner independent of the disputed author. For a single-maintainer portal, disclose self-review and allow a named external reviewer if available.

## 4. The playbook at the point of decision

Check `seikika rebellion list` for an existing case and use `seikika rebellion show` to inspect its history. Use `seikika rebellion file` to raise a challenge. Only a principal authorized by the adopter can use `seikika rebellion reject` to record the adopter’s rejection.

Use `seikika rebellion respond` for a decision or appeal. Rejection alone leaves the gate unchanged. Before delegating authority to hold it, use `seikika rebellion digest` to pin the exact rule. Verify the resulting case and effective gate separately.

1. **Invite the challenge.** On the rule detail, rollout plan and failing finding, show its purpose, owner, version, affected scope and a “Challenge standard” action. Make it available from a passing rule and by reference before installation. Offer the same contract to CLI and MCP callers. Let the filer choose a private evidence attachment.
2. **State the refusal plainly.** Use “We share the goal of __. We reject __ for __ because __. We observed __. While this is reviewed we will __. Evidence that would change our view is __.” Require only the subject, scope, explicit stance and reason to register dissent. Gather remaining evidence during review. The agent should label estimates and point to a checkable artifact when it has one.
3. **Set the local effect.** Show the effective gate and who owns it before confirming. For a delegated refusal, the adopter may hold the specific gate, choose an alternative check, or continue enforcing under protest. Name the interim owner, affected consumers, review-by date and fallback for every hold. A reserved or unspecified delegation permits recording dissent only. Provide the organization's expedited decision route for imminent harm.
4. **Hear the case.** The steward restates the objection in terms the adopter recognizes, tests the smallest counterexample and records agreed facts, disputed assumptions and affected parties. A team can attach independent corroboration or contrary evidence. Ask the people who pay the cost of each alternative. Preserve both positions if no agreement is possible.
5. **Decide and appeal.** The source steward may correct, narrow, replace, retire or uphold the requirement. The adopter may withdraw its declaration, keep a permitted divergence or comply under protest. Record the reason, evidence, decision maker and remedy for each material objection. Give both parties access to an independent appeal authority for the contested scope. That authority can affirm, modify or remand within its mandate. The previous disposition remains in history.
6. **Close the loop.** Publish the successor revision or interpretation and notify affected adopters through their existing review channel. Ask the filer to rerun the counterexample. Show “fix published” until the adopter verifies the remedy or records why it still objects. When an acknowledgment or review deadline passes, expose age and escalate to the designated backup. A clock cannot infer consent. At hold expiry, apply the predeclared fallback and surface the change before the next gated action. The rejection stays on record until explicitly withdrawn, resolved or archived against a superseded revision.

Good-faith filing, withdrawal and losing an appeal must carry no performance penalty. Reviewers may consolidate duplicate claims and challenge fabricated evidence through existing conduct or credential processes. Preserve independent declarations, offer a confidential escalation route outside the author's reporting line, and publish only audience-appropriate rationale. Never require a team to disclose personnel or customer details to establish standing.

## 5. Protocol and report integration

The current repository has pinned packages, decision-backed waivers, a baseline ratchet, and composition of Git-published and staged reports. A waived failure remains visible and can count toward a level. Federation's design gives the child read-only parent rules and monotonic tightening. Allowing a local hold against a mandatory inherited rule would **change that governance decision**. Operators enable that effect by adopting an explicit charter. The proposal leaves source definitions under their owner's control. [8–12]

**Identity.** Address a requirement by stable issuer and standard ID, a clause or rule ID where available, and immutable revision or digest. Record resolved parameters if they change the requirement. Give the adopter and assignment stable identities independent of display names and report paths. Keep source location, package pin, import path and parent assignment as provenance. For local or external material lacking IDs, mint a local binding and pin the fragment or cited edition. An invalid manifest can be challenged by file, revision and clause in a separately readable decision record before a successful load. A rename needs an explicit alias. Distinct obligations that happen to run the same check keep distinct bindings.

**Decision record.** Start with reviewable Git data alongside a portal and outside the disputed manifest. Minimum declaration fields are case ID, assignment reference, revision, adopter and scope, stance, reason, authenticated actor and recorded time. Record delegation on an act made for the adopter. Subsequent events carry an event ID, case ID, expected predecessor, kind, actor, timestamp and payload. Attach evidence by access-controlled reference. Store the owner's acknowledgment, findings, dated local effect, appeal and final dispositions as attributed events. Git review or a verified service writer establishes authority. Text in a submitted artifact cannot grant permissions. A future served API should append through the same authorization and validation rules.

**Independent report fields.** Show the standard's observed result and evidence, the adopter's explicit stance, the local gate decision, and the case's review status. A portal can simultaneously display “failed · rejected · enforcing · under appeal.” A successful test may coexist with rejection. A waiver remains an independently attributed decision. Keep operational rollout progress and due dates available beside these fields.

**Ratchet.** An authorized local hold applies only to the identified assignment, revision, scope and gate. Continue recording raw findings, levels and the counterfactual CI verdict. Report the actual exit decision and authority separately. A hold cannot raise a maturity level, erase a regression, refresh a baseline over deterioration, or suppress a different applicable requirement. If the underlying evaluation itself would cause harm, indicate that it was skipped and why. Preview restoration against the last valid baseline. A successor triggers re-evaluation and an explicit decision about any new hold. Staging a new revision must show its default gate and any outstanding objections before promotion.

**Transport.** Publish a versioned, capability-advertised section or companion artifact through the existing report-source mechanism. A standalone portal gets the same local functionality offline. Show upstream submission and acknowledgment separately from the local declaration. On import, check trusted source and audience, deduplicate by originating adopter and event ID, verify revision and lineage, and reject divergent event contents with the same ID. A replay is idempotent. A stale predecessor causes a conflict requiring reconciliation. Missing events, stale snapshots and unsupported readers show incomplete coverage. A report from a child can describe its own gate only. Parent-side checks retain the parent's independent verdict. An older consumer must continue to see the original findings and enforce its existing gate until it supports and opts into the new contract.

## 6. A case from declaration to repair

Consider a hypothetical package rule requiring the same human approval step for every release workflow. A repo portal uses a generated release workflow. Its approval already occurs on the protected publishing environment. An operator-authorized agent files the exact package pin, rule, generated workflow and evidence from a deployment test. Its declaration says, “We reject the workflow-level requirement here. Regeneration removes it. We can prove that publishing still requires approval.”

The local authority permits equivalent controls. It holds only this rule's gate for the generated file, records the environment approval check and sets a review date. The raw finding remains visible. The package author tests two fixtures, one with protected publishing and one where publishing bypasses approval. They revise the rule to accept either correct placement and keep the bypass fixture failing. The adopter upgrades the pin, verifies both fixtures, removes the hold and records adoption. The parent sees a historical rejection, an upstream correction and a verified recovery. A second team waiting for the same upgrade records a delay unless it independently declares rejection. If the approval rule were reserved centrally, the same case and evidence would travel while its gate continued to enforce.

## 7. Measure what the fleet can know

Use an **adopter–assignment–revision** as the exposure unit. One team’s many entities, agent retries and multiple federation paths can establish impact, but they cannot manufacture additional adopters. Keep canonical origin identity through diamonds and mark uncertain identity unresolved. Publish as-of time, reporting coverage, raw counts and denominators. Keep affected-entity counts as a separate measure of scope.

| Measure | Definition and interpretation |
|---|---|
| Coverage | Fresh, rebellion-capable assignment observations divided by all applicable assignments in the rollout inventory. Break out legacy, stale and missing. A central registry of assignments or a dated rollout cohort supplies the denominator. If no roster exists, report observed counts only. |
| Explicit rejection | For each revision and cohort, count distinct covered assignments with an active authorized rejection. Divide by covered applicable assignments. Also show cumulative ever-rejected in the cohort, so a repaired release keeps its history. List pending challenges, implementation delays, withdrawals and unknowns separately. |
| Governance response | From first receipt, measure time to acknowledgment and reasoned disposition. Show median and upper percentile with sample size for completed cases, plus age and count of still-open cases. Break down appeals, reversals, outstanding interim holds and repeated objections after a successor. |
| Learning and cost | Show cases leading to verified correction, narrowed scope, upheld rule, accepted local divergence, or unresolved disagreement. Link a resulting source change to its cases once. Compare actual rework, filing burden and time spent under a hold when the adopter supplies evidence. |
| Safety to speak | Ask adopters privately whether they saw a questionable rule, raised it and received a fair hearing. Sample silent rollouts and compare with recorded cases. Limit access and suppress identifiable small groups. Use patterns to investigate barriers rather than rank teams or agents. |

Example: 20 assigned teams, 16 fresh capable reports, three active rejections, two ordinary delays and four teams without usable observations gives coverage of 16/20 and observed active rejection of 3/16 (18.75%). Across all 20, active rejection could range from 3/20 to 7/20 given the missing observations. A retry, three findings on one team, or a second path to its report leaves those counts intact. A high rate calls for examination of the defect and exposure. A low rate can reflect sound standards, fear of speaking, or poor reporting. Set no target rate or leaderboard. One reproducible material defect warrants review at any rate.

### What the internal portal can claim

[Maintainers require a genuine answered case](../decisions/D01MA3ME4T13K16QTKGZ26R80NN.md)
and compliance with the contest limit for gold. Route real objections through
[the hearing channel](https://github.com/seikika/seikika/issues/211).
Acknowledge within one day and decide within seven days. Use fixtures to rehearse
routing and appeals. Keep rehearsals out of the live journal.

The internal portal evaluates use of the process. Perceived safety is a
separate, currently unassessed question. An independent reviewer should invite
voluntary confidential feedback from affected contributors, including people
who have never filed a case. Ask whether they could challenge a standard
without repercussions and what prevented them. Disclose the audience and use
before collection. Keep raw responses out of the repository, portal and
journal. Share only an aggregate conclusion when respondents cannot be
identified. Otherwise leave it unassessed. Revisit after changes to the
hearing route or reports of retaliation.

## 8. Adoption and acceptance

Start with declaration, acknowledgment and read-only reporting on a local rule and a consumed package. Then exercise federation with two sources and a legacy reader. Enable local enforcement effects only after operators have tested delegation, reversal, baseline preservation and visibility to the accountable gate owner. Each portal sets and publishes its own acknowledgment and decision deadlines, backup reviewer and hold-expiry policy. Adopted policy should appear in the filing preview.

Pilot with a package author, affected operators and an independent reviewer. Before the trial, register scenarios for a defective rule, a valid but inconvenient rule, a genuine rollout delay and a reserved obligation. Compare the proposed path with the same work using an issue, a decision record and today's waiver. Have an independent reviewer judge classification, evidence, actual gate effect and recovery without seeing which process produced the record. Include administrative effort, missed objections and erroneous suspensions in the results. Expand only when these cases demonstrate all of the following:

- An authorized agent can locally reject a local standard and a package standard with no parent available. An agent lacking delegation can raise the same evidence without changing the team's stance or gate.
- A failing, delayed, silent or waived assignment generates zero inferred declarations. A passing rule can receive a declaration. A reserved rule can receive a declaration while continuing to enforce.
- A narrow hold leaves other bindings enforceable and preserves the raw baseline. Restoration reports the counterfactual regression. Invalid manifests can still receive a case.
- Two paths to one declaration count once. Identically named independent standards remain distinct. Lost publication, old readers, concurrent responses, restricted evidence and a superseding revision all produce explainable states.
- A reviewer can trace a single counterexample to a reasoned source decision, an appeal when requested, and a verification at the adopter. The steward can see and act on an unresolved objection even when every other adopter accepts the standard.

**Operator configuration.** Place `rebellion-policy.json` beside the manifest. Treat the charter and case journal as operator-controlled decision data. Protect their write path with the same checkout ownership and review controls used for the manifest. The served API enforces authenticated permissions, while a person with filesystem access can read committed contents. Store sensitive evidence in an access-controlled system and include a reference. Deploy the served decision store on durable, writable storage shared by writers that need to see the same cases. Each local CLI identity is an OS account; agents sharing an account share that authority. Delegate different accounts or served identities when individual attribution matters.

Fleet reports apply a seven-day freshness window. Counts cover visible, explicitly published assignment observations. Duplicate fresh publications with incompatible heads are reported as conflicts. Missing sources and reports from older clients contribute to coverage diagnostics. Without an independent rollout roster the portal has no fleet-wide adoption denominator. Ever-rejected counts, case backlogs and duration samples cover the currently published assignment revisions. Superseded revisions and their cases remain readable in `historicalAssignments`. Timeline summaries use nearest-rank percentiles and show sample sizes. The disposition interval ends at the first reasoned source decision. A remand preserves that timestamp and returns the case to the hearing queue. While an appeal is pending, it belongs to the appeal queue even when the source has already decided. Overall open-case age starts at filing. Hearing and appeal ages start when the case entered the current queue. Older publications with missing queue timestamps still contribute to backlog counts, while time distributions include only measured intervals. A legacy disposition with no confirmed first-decision timestamp increments `unknownFirstDispositionCases`. The confidential interview and human appeal procedures above remain governance practices operator teams carry out.

## Sources

1. Amy Edmondson, field study, 1999. [Psychological Safety and Learning Behavior in Work Teams](https://doi.org/10.2307/2666999).
2. James Detert and Ethan Burris, two-phase field study, 2007. [Leadership Behavior and Employee Voice](https://doi.org/10.5465/amj.2007.26279183).
3. Kim Scott, practitioner interview. [Stanford Graduate School of Business on soliciting and rewarding criticism](https://www.gsb.stanford.edu/insights/radical-candor-communication-shift-can-transform-your-career).
4. Albert Hirschman, political economy, 1970. [Exit, Voice, and Loyalty](https://books.google.com/books?id=Owe3AAAAIAAJ).
5. Elinor Ostrom, research synthesis, 2010. [Beyond Markets and States](https://doi.org/10.1257/aer.100.3.641).
6. Pete Resnick, informational RFC, 2014. [RFC 7282, especially sections 3 and 6](https://www.rfc-editor.org/rfc/rfc7282.html).
7. NASA, institutional procedure. [NASA Governance and Strategic Management Handbook, formal dissent](https://nodis3.gsfc.nasa.gov/NPD_attachments/N_PD_1000_000C_December2023.pdf).
8. Seikika, [Waivers](waivers.md).
9. Seikika, [Ratchets](ratchets.md).
10. Seikika, [Packages](packages.md).
11. Seikika, [Federation, especially composition and monotonic tightening](federation.md).
12. Seikika, [Federation inventory and source identity](federation-inventory.md).
