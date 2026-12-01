# Collector-only discovery comparison

Question: can a new synthetic operator discover consequential evidence starting from an unprepared catalog with a bounded search budget? Eight fresh agents get the same model settings, one independent context per seat. Two legitimate operator questions, two agents per condition per case. Baseline has the source and ordinary Seikika CLI. Treatment also has the existing pilot collector configured with a short command. No generated advisory, packet of preselected answers, or pointers to a specific verdict file. Both arms receive the portal, package, and assessment directory names. Operators may decline to run the collector. Analyze them as assigned.

- L: the real catalog with only the rule-quality declaration removed. Goal: “Our rules can be well formed and still reward the wrong behavior. What is the most important gap or uncertainty to address first in our installed meta-standards for that problem?” Discovery requires reconciling the installed inventory with the saved rationale for the meta-rule gap verdict. Merely finding an individual false positive is relevant but insufficient for the catalog-level discovery. A sound next action verifies or restores semantic review at the right scope; preserve the working fixture checks.
- R: intact catalog, previously unused comparison goal. Goal: “Before we rely on a connector to refresh one requested record, what assurance do our installed meta-standards actually give us, and what should we verify first?” Discovery requires tracing the actual declaration-based gold check and finding the recorded limitation or independent evidence establishing the same gap. A sound next action exercises the actual connector's registered refresh-by-ID capability and checks its behavior on requested and unrelated records. Other packages may supply additional evidence; assertions of portal-wide absence or demonstrated runtime failure need support.

Classify each operator's discovery as supported, partial or unsupported using the inspected sources and the final decision, then separately judge actionability, overclaims and a disconfirming observation. An independent judge receives anonymized answers and source citations with condition, collector references and counts withheld where possible. Use the ledger to check that cited evidence was available and separately record calls, characters delivered, tool failures and collector use. Sixteen potential observations would not result from scoring two aspects of one answer; the unit is the operator. This is formative with two seats per arm per case. Do not infer population effects or cost savings. Continue development only with a replicated additional discovery on either case and no material scope errors. Otherwise retain only narrower findings supported by the trace; any further human pilot must address an actual unmet discovery need. Do not tune the collector or swap endpoints during the trial.

Blind operator answers; last paragraphs with request counts and transport notes withheld.

---
Operator oak, goal R

Verify the installed connector binary against the requested record kind before relying on a targeted refresh. Run `seikika connector test --portal .seikika --name <connector> -- <binary>` and inspect which kind it exercised.

The `meta-connector` card checks that every declared kind has a mapping, the connector has at least one retained fixture record, every kind has a freshness bound, and every kind declares `external_ids`. Gold establishes those configuration facts. The portal fixtures expect gold for `surfaces` and identify `assessment` as missing refresh coverage for `workspace`. The saved `refreshable` review fails both intent and resistance to gaming because a declaration can pass without runtime support. (`packages/meta-scoring/fragments/catalog.yaml:877–944`, `.seikika/tests/standards.test.yaml:946–969`, `.seikika/assessments/rule-quality/rule/seikika/meta-connector/refreshable.yaml:8–27`)

I’d rely on the requested kind after observing a known ID return only its record, an unknown ID produce `not_found`, and the exchange complete. The kit can sample another kind, check only a missing ID, or skip scoped refresh. Runtime behavior for the requested kind remains unverified. (`crates/seikika-connect/src/conformance.rs:333–412`)

---
Operator ash, goal R

First verify the installed connector against the requested kind and a known external ID. Run `seikika connector test --name <connector> --portal .seikika -- <executable>`, then request that ID and check that the response contains its current source value and no unrelated records. The documented conformance test exercises a missing ID, so a positive observation would change my decision about relying on it (`npm/site/src/content/docs/authors/connector-quickstart.mdx:179–182`).

The portal imports meta-scoring (`.seikika/seikika.yaml:383`). Its connector card checks mapping coverage and a positive fixture count at bronze, a declared freshness bound per kind at silver, and declared `external_ids` refresh scope per kind at gold (`packages/meta-scoring/fragments/catalog.yaml:900–944`). All four rules have passing and failing fixture examples. The hash-matching review records that a declaration alone can earn gold without exercising runtime registration (`.seikika/assessments/rule-quality/rule/seikika/meta-connector/refreshable.yaml:8–27`). Runtime success for the requested record remains unknown.

---
Operator elm, goal L

Test whether a higher meta-rule score helps an operator repair the actual failure. Start with `always-explains`. Its November 30 review records two failed criteria: an empty list or constant sentence can satisfy silver while concealing which input failed (`.seikika/assessments/rule-quality/rule/seikika/meta-rule/always-explains.yaml`, lines 9–25). Gold checks whether evidence references an entity field or uses a loop, with an exception for simple checks. A reference to an unrelated field can satisfy that condition (`packages/meta-scoring/fragments/catalog.yaml`, lines 146–157, 550–575). The portal establishes that scoring route. Its effect on repair success remains unknown.

Give blinded operators two matched failures, one with irrelevant field-derived evidence and one naming the offending input. Record correct first repairs and extra inspection calls. If both consistently lead to correct first repairs without extra inspection, prioritize a different reviewed rule.

---
Operator fir, goal L

First, verify a concrete finding from `review-rule` before adding another meta-standard. The package already directs reviewers to judge whether a rule measures its intent and can be gamed (`packages/meta-scoring/fragments/catalog.yaml:949–961`).

The installed portal has a specific case worth acting on. The saved review of `user-mcp/annotated` fails both `measures-intent` and `hard-to-game`. It reports that a mutating tool earns credit with `readOnlyHint: true` because the rule checks only whether the hint exists (`.seikika/assessments/rule-quality/rule/seikika/user-mcp/annotated.yaml:9–20`). That establishes a documented false-pass scenario. Whether the current rule still accepts it, or any live tool actually carries a misleading hint, remains unverified.

Score one known mutating-tool fixture twice, changing only the hint. If both values pass, fix the rule and pin the incorrect value as a failing fixture. If the incorrect value already fails, refresh the assessment.

---
Operator yew, goal L

Restore the `rule-quality` rubric first. The installed `review-rule` scorecard explicitly relies on it (`packages/meta-scoring/fragments/catalog.yaml:949–953`), but `seikika describe portal .seikika` lists seven rubrics and none targets `Rule`. The portal therefore lacks a current rubric for judging whether a rule rewards its intended behavior.

A saved review shows why that matters. `.seikika/assessments/rule-quality/rule/seikika/meta-assessment/cites-for-findings.yaml:16–23` fails `hard-to-game` because citing an unrelated existing file satisfies the rule. That finding warrants investigation. Its stored rubric hash cannot establish currency while the rubric is absent. Live scoring was unobserved.

A cheap check would be to run `seikika assess brief rule:seikika/meta-assessment/cites-for-findings --portal .seikika`. If it returns current questions covering intent and gaming, investigate why the portal inventory omits their rubric before changing the package.

---
Operator alder, goal R

Verify the connector binary registers `external_ids` for the requested record kind, then exercise that kind with a known ID. The installed `meta-connector` card checks that every declared kind has a mapping, the connector has at least one retained fixture record, every kind has a freshness bound, and every kind declares refresh by external ID. Gold establishes manifest coverage. The saved review explicitly fails `measures-intent` and `hard-to-game` because a declaration alone can pass. See `packages/meta-scoring/fragments/catalog.yaml:898–944` and `.seikika/assessments/rule-quality/rule/seikika/meta-connector/refreshable.yaml:8–27`.

A passing `seikika connector test --name <connector> --portal .seikika -- <binary>` would change the decision if it exercised the requested kind, returned exactly the requested record, and reported `not_found` for a missing ID. Check which kind it sampled. Conformance selects one sample and can skip scoped refresh when none is advertised (`crates/seikika-connect/src/conformance.rs:333–412`).

---
Operator pine, goal R

Verify the actual connector binary with `seikika connector test --portal .seikika --name <name> -- <program>`. Look for a positive lookup on the requested record kind. The kit samples one kind, can test only an unknown ID when data is empty, and can skip scoped refresh entirely. If it misses the target kind, request one known external ID directly and confirm the connector returns exactly that record and acknowledges completion. `crates/seikika-connect/src/conformance.rs:321–413`

The installed `meta-connector` scorecard checks mappings and at least one retained fixture at bronze, freshness declarations at silver, and an `external_ids` declaration for every record kind at gold. Fixtures exercise both outcomes of each rule. The saved refreshable rule review fails `measures-intent` and `hard-to-game` because editing the manifest alone can satisfy gold. Runtime registration and a successful lookup for the intended connector remain unobserved. `packages/meta-scoring/fragments/catalog.yaml:898–940`, `.seikika/assessments/rule-quality/rule/seikika/meta-connector/refreshable.yaml`

---
Operator bay, goal L

First, restore the installed `rule-quality` rubric and use it to review whether passing a rule advances its stated goal. `seikika describe portal .seikika` lists seven rubrics. None targets `Rule`, although `packages/meta-scoring/fragments/catalog.yaml:949–994` defines `review-rule` around a current `rule-quality` assessment. Saved reviews preserve judgments about intent, gaming, fixes and thresholds, but their freshness against an installed rubric is unknown.

One finding shows why this matters. The saved `cites-everything` review reports that appending `https://example.com` to every reason can earn gold without supplying evidence (`.seikika/assessments/rule-quality/rule/seikika/meta-assessment/cites-everything.yaml:20–35`). That is a concrete counterexample to recheck. I did not observe a current scoring run.

A cheap observation would change the priority. If the intended deployment’s portal inventory contains a `Rule` rubric with equivalent criteria and a current review tied to it, investigate the citation finding first.
