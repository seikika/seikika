# Closing the Root Assessment's Findings: Voice, Grain, Exits and the Brief

*Status: built, 2026-12-03 (D01M8Z2FXGPT86NTKBEAVKGYMW1); §7 lists where the build differs from
this proposal. About the box ([seikika-and-tools.md](./seikika-and-tools.md),
D01M7ZRAJT47W11X5X3FEJ6QTX8): how the box scores the standards it carries, gives the teams
under them a voice, and lets an accepted failure end. Layers: **maintainer** (Seikika for
Seikika acts on its own root assessment), **operator** (`meta-voice`, waiver exits and the root
brief are operator tools) and **package author** (`packages/meta-scoring` ships them). Follows
[standards-graph.md](./standards-graph.md) (D01M8Y571ZWW2ETYM027VJ8N5AX) §7.*

---

## 1. Conclusion

The root assessment of this repository (`.seikika/assessments/portal-quality/portal/seikika.yaml`)
left four findings open. Three become deterministic leaf rules. The fourth was the wrong fix for a
real cost.

| Finding | What the evidence says | Design | Judged after this |
|---|---|---|---|
| **The charter's "give affected teams a voice" has no scorecard** | Google's static-analysis platform measures voice as a per-analyzer "Not useful" rate, holds it under 10% and disables analyzers that stay above. RFC, PEP and KEP processes require a reasoned disposition for every objection, and KEPs measure time in each state (§2) | A `meta-voice` card on the root `Portal`. Its rules read the rebellion journal and the waivers, so none of them needs an agent. First, Seikika for Seikika adopts its own rebellion charter | Nothing new |
| **`sdlc-stage-quality` should judge per layer** | In 23 of 24 (layer, criterion) pairs, the stages of one layer got different verdicts. Batching 5 items into one LLM judgement flips 9–16% of verdicts. Frameworks that keep cost down sample units; they don't merge them (§3) | **Rejected as stated.** Keep the stage grain. Move the half of `executable-exit` that a rule decides to `sdlc-stage`, and make `beyond-one-reference` a rule once stages declare references. Make the roll-up question itself deterministic: a rubric is a roll-up candidate only when its children's verdicts agree | 5 criteria per stage instead of 6 (162 → 135 refresh verdicts) |
| **The three `release.yml` waivers have no exit** | Every exception system surveyed expires by date or scopes the waiver to a version. cargo-deny and cargo-audit flag a waiver once its finding is gone. Here, a whole-rule waiver hid an unhashed `curl \| sh` install of dist in every build job (§4) | Patch `release.yml` under the existing `allow-dirty` and delete the waivers. For every other waiver: a required `expires`, an optional `until` list (`finding-absent`, `subject-changed`, `issue-closed`), and `findings:` fingerprints narrower than the rule. `meta-waiver` checks them | Nothing new |
| **The root rubric's own findings** (standards-graph §7) | The root assessor re-judged campaign end dates that `meta-campaign/dated` already decides. Open Code Review's rules defer to deterministic tools explicitly | `health-campaign/closes-when-met`; waiver reasons in the root hash; a brief that marks what is already gated and adds owners, fan-out, campaign contents and deferred rationales; `portal-quality` scoped to the described portal (§5) | One rubric edit, one re-assessment |

**Order of work** (§6): first `release.yml` and the waiver schema, because they close a security
exception. Then one edit to the root rubric and its brief. Then the criterion split in `sdlc-stage-quality`, which judges stages of all four layers. Last,
the voice card, which needs this repository's own rebellion charter first.

## 2. A voice the portal can measure

### 2.1 What the charter asks

The [charter](../../npm/site/src/content/docs/philosophy/index.md) says the people who carry out a
standard often see its defects first, and that a team must be able to bring that back to the
author. Seikika's mechanism is **rebellion** ([standard-rebellion.md](./standard-rebellion.md),
D01M8HE3BTB45Z4K0F0MH2SG20Q). A team declares a scoped, reasoned rejection. The steward
acknowledges, hears and decides it, and an appeal owner reviews contested decisions. Each case
already records `acknowledgeBy`, `decideBy`, `holdUntil`, `acknowledgedAt` and `decidedAt`
(`crates/seikika-model/src/rebellion/mod.rs`). Today no card reads them. The CLI cards score only
the `rebellion` command's help and docs, and `maintainer-benchmark` scores only the form of
`.seikika/benchmarks/rebellion-ab.yaml`. This repository has no `rebellion-policy.json`, so it has
not adopted the charter its own docs recommend.

### 2.2 How others measure it

| Source | Mechanism | Measure |
|---|---|---|
| Google Tricorder ([SWE book ch. 20](https://github.com/abseil/abseil.github.io/blob/master/resources/swe-book/html/ch20.html)) | A "Not useful" button on every finding files a bug against the analyzer's owner | Under 10% effective false positives for code-review analyzers. Analyzers whose owners don't fix a high rate are disabled |
| [RFC 7282](https://www.rfc-editor.org/rfc/rfc7282.html) §3 | Rough consensus | Every objection is addressed, not necessarily accommodated |
| [Rust RFCs](https://github.com/rust-lang/rfcs/blob/master/README.md) | Final comment period with disposition merge, close or postpone | Ten calendar days; a rationale comment when the reasoning isn't clear |
| [PEP 1](https://github.com/python/peps/blob/main/peps/pep-0001.rst) | Rationale section and Rejected Ideas | Dissenting opinions are documented |
| [KEP-0000](https://github.com/kubernetes/enhancements/blob/master/keps/sig-architecture/0000-kep-process/README.md) | `rejected`, `deferred` and `withdrawn` are kept as history | Proposed metrics: time in each state, rejection rate, orphaned KEPs |
| [GitHub delegated bypass](https://github.com/github/docs/blob/main/content/code-security/concepts/secret-security/delegated-bypass.md) | Requests go to reviewers; the requester learns the outcome | Requests expire after 7 days |
| [Conftest exceptions](https://github.com/open-policy-agent/conftest/blob/master/docs/exceptions.md), [zizmor configuration](https://github.com/zizmorcore/zizmor/blob/main/docs/configuration.md) | Exceptions are tallied separately; a disabled rule hides its findings from the suppressed count | Exception count per policy |

No developer-portal product we could verify (Cortex, Soundcheck, OpsLevel, Port, DX) measures how
fast an exemption is decided or how often a rule is rejected. Cortex and Soundcheck record who
exempted what, and why. Tricorder's 10% threshold is the one published number. Its probation and
removal tiers (10% and 25%) come from search snippets of the ICSE 2015 paper and are unverified.

### 2.3 The `meta-voice` card

On `Portal`, from new fields that `seikika describe portal` rolls up from the rebellion journal
and the waivers. Every rule is a CEL check.

| Rule | Level | Passes when | Basis |
|---|---|---|---|
| `charter-adopted` | bronze | `rebellion-policy.json` exists, and every assignment names a steward, an appeal owner and acknowledge and decide durations | standard-rebellion §3. Requiring an appeal owner is our own inference: PEP 1 has none |
| `answered-on-time` | silver | No open case is past `acknowledgeBy` or `decideBy` | KEP time in state; GitHub's 7-day expiry. The durations are the charter's, not ours |
| `reasoned-dispositions` | silver | Every decided case has a disposition from the closed set and a rationale | RFC 7282 §3, PEP Rejected Ideas, Rust FCP |
| `rules-heard` | gold | No gating rule has waivers plus upheld rejections on more than `${param:contestedRulePercent}` (default 10) of its applicable entities, unless its owner answered within the window | Tricorder's 10%, with waivers standing in for "Not useful". The equivalence is our inference |

The card is deliberately about the portal, not about each rule. Most rules have no cases, and one
answer per portal is the cheapest question that still names the overdue case or contested rule in
its evidence. W3 in [meta-standards.md](./meta-standards.md) (`health-rule/rarely-waived`, > 20%)
becomes `rules-heard`. Use one threshold, Tricorder's, unless a pilot shows it wrong.

**What it doesn't measure:** whether people feel safe to object. Edmondson's and Detert and
Burris's results (standard-rebellion §2) are about perceived openness, which a journal cannot
show. An empty journal is ambiguous: either no one disagrees or no one dares. So
`rules-heard` doesn't pass on an empty journal: `meta-voice` stays at silver until at least one
case has been filed and answered. The [rebellion trials](../../experiments/rebellion-ab/README.md) are the
evidence that agents use the route when invited. Their protocol-2 comparison is still designed,
not run.

**Seikika for Seikika first.** Commit `.seikika/rebellion-policy.json` with `group:maintainers` as
steward, a named appeal owner outside the rule author where one exists (self-review disclosed when
not, as §3 of the playbook asks), and the playbook's durations. Then record the dispositions of
this document as the first cases. §3 rejects a root finding with evidence; that is exactly the
case the card should see answered.

## 3. Grain: why the stages stay stages

### 3.1 The finding and what we measured

The root assessor argued that `sdlc-stage-quality` should judge each `SdlcLayer` once and name the
failing stage. Its premises were sound: stages have no separate owner, and the rubric costs 162 of
the portal's refresh verdicts (27 stages × 6 criteria). We checked the committed verdicts.

| Criterion | Layers where every stage got the same verdict |
|---|---|
| `executable-exit` | 0 of 4 |
| `agent-can-complete` | 0 of 4 |
| `reuses-artifacts` | 0 of 4 |
| `decoupled-from-core` | 1 of 4 (maintainer: all pass) |
| `fast-feedback` | 0 of 4 |
| `beyond-one-reference` | 0 of 4 |

The faults are properties of the stage, not the layer. A layer judgement would have to name about
three failing stages per criterion: about 7 stages × 6 criteria, some 40 items in one judgement.

### 3.2 What the frameworks do

| Framework | Unit of judgement | How cost stays bounded |
|---|---|---|
| [OWASP SAMM](https://github.com/owaspsamm/website/blob/main/content/en/docs/preparation/defining-scope.md) | Evidence per activity and stream; practice scores are averages | One assessment per group that "works in the same manner"; inconsistency means the scope is too broad |
| CMMI appraisal (SCAMPI) *(secondary)* | Every practice is characterized per instance, then aggregated by fixed rules | Sample basic units within subgroups |
| IAF MD 1 *(secondary)* | Sites, only when they run very similar processes under central control | √x sites, at least a quarter chosen at random. A nonconformity triggers a check for a systemic cause |
| [Google large-scale changes](https://github.com/abseil/abseil.github.io/blob/master/resources/swe-book/html/ch22.html) | One expert reviews a mechanical change once | Local owners review only where context needs them |
| [OpenSSF Scorecard](https://github.com/ossf/scorecard/blob/main/README.md) | Per check per repository | "Aggregate scores… tell you nothing about what individual behaviors a repository is or is not doing" |

LLM judges add a limit of their own. *Judged in Company* (Xie and Alanwar, arXiv 2610.40241,
abstract only) reports that 9–16% of verdicts differ from single-item grading at 5 items per
prompt. Batch prompting (Cheng et al., EMNLP 2023 Industry) holds accuracy only up to about 6 items.
G-Eval's reference code uses one prompt per dimension. Both figures are secondary until we read
the papers.

### 3.3 The rule for rolling up

Roll a child rubric up to its parent only when all of these hold:

1. **One owner, one source.** The children share an owner and a source file or template, so one
   fix lands everywhere. *(SAMM, IAF MD 1, Google LSCs)*
2. **The children agree.** In committed assessments, at least `${param:rollUpAgreement}` (default
   80%) of (parent, criterion) pairs have the same verdict for every child. *(SAMM: inconsistency
   means the scope is too broad. The threshold is ours.)*
3. **The finding names the child.** The parent rubric's guidance asks for the failing child's id.
   *(SCAMPI, Scorecard)*
4. **Small judgements.** A parent judgement covers at most about 5 children per criterion; larger
   parents are briefed in slices. *(Batching results; the cap is our inference)*

Conditions 1, 2 and 4 are counts. `seikika describe portal` adds `rollUpAgreement` to each rubric
record whose kind has a judged-or-judgeable to-one parent. `meta-portal/judges-each-chain-once` is
unchanged. `portal-quality`'s `judges-at-the-root` stops asking the assessor to find roll-ups and
asks only whether a listed candidate's findings would still name the child. On today's data,
`sdlc-stage-quality` scores about 4% agreement and is not a candidate. The root finding is
disposed of as **upheld for cost, rejected for grain**.

### 3.4 What we do instead

The cost was real. Move the parts a rule decides out of the rubric.

| Criterion | Evidence | Change |
|---|---|---|
| `executable-exit` | All 8 stages with an empty `checks:` list failed it. The 19 with checks split 12 pass, 6 fail, 1 unsure | New rule `sdlc-stage/has-exit-check` (bronze): `checks` is not empty. The criterion keeps only "does a listed check fail when the exit is not met?" |
| `beyond-one-reference` | Already flagged by the determinism grader and waived under D01M8Y571ZWW2ETYM027VJ8N5AX until stages declare their references | Add `references:` to stage records; rule `sdlc-stage/beyond-one-reference` (silver) counts them; drop the criterion and its waiver |

That leaves 5 judged criteria per stage (`executable-exit` stays, narrowed), 135 refresh verdicts
instead of 162. Incremental cost is
lower still: 3 of the repository's 774 commits touched the stage files, and all 27 stage
assessments are fresh. The waiver on `meta-rubric/judgement-only` for this rubric is deleted in
the same change, which is the exit it named.

## 4. Waivers that end

### 4.1 What exception systems carry

| System | Expiry | At expiry |
|---|---|---|
| [Azure Policy exemptions](https://github.com/MicrosoftDocs/azure-docs/blob/main/articles/governance/policy/concepts/exemption-structure.md) | `expiresOn`; `exemptionCategory` is `Waiver` or `Mitigated` | Kept for the record, no longer honored |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny/blob/main/docs/src/checks/advisories/cfg.md) | `expiry` per ignore; `unused-ignored-advisory` | The advisory is reported again with an `advisory-ignore-expired` diagnostic; an unused ignore warns or fails |
| [cargo-audit](https://github.com/rustsec/rustsec/blob/main/cargo-audit/audit.toml.example) | No date; `warn_unused_ignores` | Warns when an ignored advisory no longer applies |
| [Trivy](https://github.com/aquasecurity/trivy/blob/main/docs/guide/configuration/filtering.md) | `expired_at`, and `purls` that pin a version | The ignore stops applying |
| [OSV-Scanner](https://github.com/google/osv-scanner/blob/main/docs/configuration.md) | `effectiveUntil`; package overrides by version | The ignore stops applying |
| [Snyk](https://github.com/snyk/user-docs/blob/main/developer-tools/snyk-cli/commands/ignore.md) | `expires`, default 30 days from the CLI | The ignore stops applying |
| [Kyverno PolicyException](https://github.com/kyverno/website/blob/main/src/content/docs/docs/guides/exceptions.md) | Compensating controls re-checked on every evaluation | Not granted while a control fails |
| [NIST OSCAL POA&M](https://github.com/usnistgov/OSCAL/blob/main/src/metaschema/oscal_assessment-common_metaschema.xml) | `deadline`; `deviation-approved` stays an open risk | Status changes |
| [todo-or-die](https://github.com/davidpdrsn/todo-or-die/blob/main/README.md) | `issue_closed!`, `crates_io!`, `after_date!` | Compile error |
| zizmor, Checkov, GitHub code scanning | None | Not applicable |

Two patterns recur. **Date expiry that reports, not deletes**: the record stays, the finding comes
back, and a diagnostic says why. **Event expiry by version or absence**: a waiver scoped to one
version, or one flagged once the finding is gone. No schema we found names an event field, so
`until` below is our name for a common practice.

### 4.2 The waiver schema

```yaml
- entity: workflow:.github/workflows/release.yml
  scorecard: maintainer-ci-security
  rule: no-medium-findings
  decision: D…                    # unchanged: an existing decision file
  category: waiver                # waiver | mitigated (Azure); mitigated requires `mitigations`
  reason: …
  expires: 2027-03-31             # required for new waivers; at most ${param:waiverMaxDays} ahead
  until:                          # optional; the waiver lapses at whichever comes first
    - finding-absent              # the rule passes without the waiver (cargo-deny, cargo-audit)
    - subject-changed: {file: dist-workspace.toml, digest: sha256:…}   # Trivy, OSV-Scanner
    - issue-closed: https://github.com/axodotdev/cargo-dist/issues/…    # todo-or-die
  mitigations: [rule:seikika/maintainer-ci-security/least-privilege-token]   # Kyverno
```

At expiry the outcome is `fail` again, with the waiver's evidence and an `expired` diagnostic, as
Azure and cargo-deny do. Removing a waiver is still a regression while the rule fails, so the
ratchet forces a decision at the exit rather than a silent lapse. `finding-absent` is checked on
every report. `subject-changed` compares a digest. `issue-closed` needs the network, so it is
checked by a connector and reported `unknown` offline, never as a pass.

`meta-waiver`, on a new `Waiver` kind fed by `describe portal`:

| Rule | Level | Passes when |
|---|---|---|
| `cites-decision` | bronze | Built today by `seikika validate` (W1) |
| `has-exit` | bronze | `expires` is set |
| `still-needed` | silver | The rule fails without the waiver (`finding-absent` would not fire) |
| `bounded` | silver | `expires` is at most `${param:waiverMaxDays}` (default 180) after the waiver's decision |
| `mitigated-is-checked` | gold | A `mitigated` waiver lists mitigations, and each passes |

This settles open question 1 in meta-standards.md: `expires` is a validate error for new waivers
and a bronze rule for existing ones.

A waiver also needs a **scope narrower than the rule**. Today's `release.yml` waivers cover
`no-medium-findings` for the whole file, so any new medium finding there is waived too. Trivy
pins a waiver to a package URL and cargo-deny to an advisory id. The Seikika equivalent is an
optional `findings:` list of fingerprints (tool rule id and location, as in the SARIF the
connector already parses). A finding outside the list fails the rule even while the waiver holds.

### 4.3 `release.yml`

**The waivers' reasons are out of date, and they hid a real gap.** They say the file has
workflow-level `contents: write` and is not edited by hand. Neither is true: top-level permissions
are `contents: read`, and `dist-workspace.toml` sets `allow-dirty = ["ci"]` to keep hand patches
(pinned dist in the plan job, job-level permissions, post-announce jobs). `zizmor --offline`
1.32.0 now reports, besides lows and informational findings:

| Finding | Line | Expands to here | Risk |
|---|---|---|---|
| `unpinned-images` ×2 (high, low confidence) | 145, `container:` | Always `null`: no target needs a cross container | None; dead code |
| `template-injection` (medium) | 176, `${{ matrix.install_dist.run }}` | `curl … v0.34.0/cargo-dist-installer.sh \| sh` | **No injection, but an unhashed install.** The plan job pins the dist binary by SHA-256 (lines 75–85); each build job runs the installer unverified |
| `template-injection` (medium) | 186, `${{ matrix.packages_install }}` | Empty: no `[dist.dependencies]`, no musl targets | None; dead code |
| `template-injection` (medium) | 190, `${{ matrix.dist_args }}` | `--artifacts=local --target=<triple>` | None: computed from repository config at the triggering ref |

A fork pull request runs its own copy of the workflow with a read-only token and no secrets, and
build jobs run on pull requests only in `upload` mode. None of the expansions is attacker-controlled
beyond what write access already allows.

**Upstream hasn't fixed these and doesn't plan to soon.** v0.34.0 is the latest release, and
`main` (932e1156) still renders the same lines (`cargo-dist/templates/ci/github/release.yml.j2`,
lines 201, 299, 320). When dist added zizmor to its own tests (axodotdev/cargo-dist PR 2576) it
disabled `template-injection` and `unpinned-images` in
`cargo-dist/tests/gallery/zizmor_testing_config.yml`. The open proposals (issues 2320 and 2573,
PRs 2387 and 2578) cover permissions and `tag-flag`, not the matrix values. No dist option removes
the lines: `github-custom-runners` can only add a container, and `github-build-setup` only inserts
steps.

| Option | Verdict |
|---|---|
| **Hand-patch under `allow-dirty`, delete the waivers** | **Recommended.** Remove the dead `container:` line and its step, and the empty dependency step. Replace the installer with the plan job's SHA-256-pinned download, per runner OS and architecture. Pass `tag-flag` and `dist_args` through `env`. A scratch copy of this patch reports no findings from zizmor 1.32.0. It is a sketch: its per-runner install step is unfinished (shellcheck, run through actionlint 1.7.12, flags its unused variables), and it changes the Windows build step's shell. Finish it so actionlint reports nothing beyond the current file's 4 shellcheck notes, and rehearse the release on all five runners before merging |
| Upstream PR | Worth sending (env indirection for `matrix.*`; emit `container:` only when a runner defines one). It can't close the waivers until a release ships and this repository upgrades |
| `zizmor.yml` ignores by file and line | Reverses D01M7Y5VWNAWB8K1DNMY31KQPQ0 and breaks on regeneration. Not recommended |
| Inline `# zizmor: ignore` only | Would hide the unhashed install. Not recommended |

**Exit.** With the patch, the waivers are deleted in the same change under a new decision, as
waivers.md §1 requires. The ratchet then fails if a later `dist generate` drops the patch, which
is the deterministic exit. If the patch has to wait, the waivers get `expires` (the end of the
`ci-security-gold` campaign, 2027-01-31) and `until: [finding-absent, subject-changed:
dist-workspace.toml]`, with `findings:` pinned to the five fingerprints above. A dist upgrade
then forces a re-review instead of carrying the waiver forward.

## 5. The root rubric's own findings

From standards-graph §7 and this session's measurements:

| Item | Change | Deterministic? |
|---|---|---|
| Campaigns met but still open (`cli-skill-coverage`, the two `-zero` campaigns: 0 short) | `describe portal` adds `entities` and `short` to each campaign record, from the committed results. New rule `health-campaign/closes-when-met` (bronze, advisory) | Yes |
| Campaigns with no end date | Already decided by `meta-campaign/dated` (4 campaigns at none). The root assessor re-judged it, which is the cost to cut | Yes, already |
| The brief doesn't say what is already gated | Each fact in the root brief carries the meta rule that decides it, and `portal-quality`'s description says not to re-judge those. This is OCR's "defer to deterministic tools" in the brief rather than the rubric text | n/a |
| Waiver reasons outside the hash | Hash `reason`, `category`, `expires` and `until` with the waiver. A reason edit then stales the root assessment, which is right: the reason is what the assessor judged | n/a |
| The brief lacks owners, fan-out, campaign contents and deferred rationales | Add: owners per family with the share that fall to the portal owner; children per parent for every judged kind (the input to §3.3); each campaign's `includes`; and rationale sentences that hand a question to judgement (the root assessor found "needs paired model runs and is not gated" by reading) | Counts are; the rationale list is a text search |
| `portal-quality` expects roots for `portal:acme` and `portal:repo` | Those are example portals the manifest includes; `review-portal` already scopes them out with `reviewScope`. Give the rubric the same scope, or emit one root per manifest. Today `assess check` lists them as missing | Yes |

These are one edit to `portal-quality` and its brief, so the root is re-assessed once.

## 6. Order of work

No time estimates (D25). Each step ends in an exit criterion.

| Step | Work | Exit criterion |
|---|---|---|
| 1 | `release.yml` patch (§4.3) and a new decision deleting its three waivers | `zizmor --offline .github/workflows/release.yml` reports no findings; actionlint reports nothing beyond today's shellcheck notes; a rehearsed release builds on all five runners |
| 2 | Waiver schema, `Waiver` kind, `meta-waiver`; every existing waiver given `expires` and `until` | `seikika validate` refuses a new waiver without `expires`; each `meta-waiver` rule decides both ways on fixtures; no regression after `--update` |
| 3 | Root rubric edit and brief (§5) | `seikika assess brief portal:seikika` lists gated facts with their rule; `assess check` shows no missing root for included portals; one fresh root assessment |
| 4 | `sdlc-stage-quality` split (§3.4) and `rollUpAgreement` (§3.3) | `sdlc-stage/has-exit-check` agrees with the 8 committed fails; `sdlc-stage-quality` has 5 criteria; its `judgement-only` waiver is gone |
| 5 | `.seikika/rebellion-policy.json`, then `meta-voice` | This document's dispositions are recorded as cases; `meta-voice` decides both ways on fixtures; S4S scores at least bronze |

## 7. As built

| Proposed | Built | Why it differs |
|---|---|---|
| `until: [finding-absent, subject-changed, issue-closed]` and `findings:` fingerprints (§4.2) | `until: [{file, sha256}]` only. `finding-absent` is `meta-waiver/still-needed`, read from the committed results | `issue-closed` needs the network and `findings:` needs a fingerprint format shared with the SARIF connector; both are deferred. No waiver remains to need them |
| `meta-waiver/cites-decision` and `has-exit` (bronze) | `not-lapsed` (bronze). Citing a decision and setting `expires` are validate errors | A rule that can never fail after validation measures nothing |
| `rollUpAgreement` on each rubric record from `describe portal` (§3.3) | `rollUps` in `seikika assess brief portal:<name>`; `portal-quality` reads it against the package's `rollUpAgreement` (80) | `describe portal` derives from fixtures, so it can't see which real stage belongs to which layer. The brief runs the connectors. `sdlc-stage-quality` measures 5% |
| `meta-voice/reasoned-dispositions` (silver) | Not a rule | The journal refuses a command without a reason, and dispositions are a closed enum, so every decided case already passes |
| `meta-voice` gates | Advisory, like `health-campaign` | `answered-on-time` reads the clock; a day passing must not fail a build |
| This document's dispositions recorded as cases (§2.3) | The charter is committed; no case is | The journal attributes each event to the local Unix account. A case written from a cloud or CI container would carry an identity no maintainer holds, so a maintainer files them from their own checkout. Until then `meta-voice` stops at silver, as §2.3 intends for an empty journal |
| `entities` and `short` on campaign records (§5) | `inScope` and `short`, the names `results.json` already uses | Same facts |
| Root brief facts (§5) | `owners`, `deferredToJudgement` (rationale sentences saying "not gated", "takes judgement", "only judgement" or "paired model runs"), `gatedBy`, and campaign goals | Children per parent is `rollUps` |

## 8. What would change this design

- **A pilot where per-layer judgement agrees with per-stage judgement** on the same snapshot
  (the calibration the grain research recommends) would lift condition 4 of §3.3.
- **Tricorder's threshold misfiring here.** If `rules-heard` flags rules that teams don't
  dispute, raise `contestedRulePercent` or count only upheld rejections.
- **An empty journal after adoption.** If no case is filed once the charter is adopted,
  `meta-voice` stays at silver (§2.3) and the next step is a reader trial of the "Challenge standard" route, not a
  stricter rule.

## Sources

Primary, read from their repositories:
- Google, *Software Engineering at Google*, ch. 20 (static analysis) and ch. 22 (large-scale changes), from the abseil.github.io repository.
- RFC 7282 §3; the Rust RFC README; PEP 1; KEP-0000.
- GitHub docs, delegated bypass; Conftest, zizmor, Azure Policy, cargo-deny, cargo-audit, Trivy, OSV-Scanner, Snyk, Kyverno, NIST OSCAL and todo-or-die docs, at the links above.
- OWASP SAMM v2, scope and scoring pages; OpenSSF Scorecard README; SLSA v1.2 principles.

Secondary or unverified, labelled where used:
- Sadowski et al., "Tricorder", ICSE 2015, and "Lessons from Building Static Analysis Tools at Google", CACM 2018: the 10% and 25% tiers, from search snippets.
- CMMI SCAMPI sampling; ISO 19011:2018 Annex A.6; IAF MD 1.
- Xie and Alanwar, "Judged in Company", arXiv 2610.40241, abstract only; Cheng et al., "Batch Prompting", EMNLP 2023 Industry, abstract only.

Measured in this repository:
- Per-layer agreement of the 27 committed `sdlc-stage-quality` assessments (§3.1).
- `executable-exit` against empty `checks:` (§3.4).
- Stage-file churn: 3 of 774 commits.
- `zizmor --offline` 1.32.0 on `release.yml`, and the v0.34.0 dist template and upstream test config read from axodotdev/cargo-dist at 932e1156 (§4.3). Issue and PR bodies were read through the search API; their comment threads were not.
- `seikika assess check .seikika` for the missing included-portal roots (§5).
