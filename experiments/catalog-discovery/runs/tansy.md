First, verify a concrete finding from `review-rule` before adding another meta-standard. The package already directs reviewers to judge whether a rule measures its intent and can be gamed (`packages/meta-scoring/fragments/catalog.yaml:949–961`).

The installed portal has a specific case worth acting on. The saved review of `user-mcp/annotated` fails both `measures-intent` and `hard-to-game`. It reports that a mutating tool earns credit with `readOnlyHint: true` because the rule checks only whether the hint exists (`.seikika/assessments/rule-quality/rule/seikika/user-mcp/annotated.yaml:9–20`). That establishes a documented false-pass scenario. Whether the current rule still accepts it, or any live tool actually carries a misleading hint, remains unverified.

Score one known mutating-tool fixture twice, changing only the hint. If both values pass, fix the rule and pin the incorrect value as a failing fixture. If the incorrect value already fails, refresh the assessment.

Eight desk commands. The first listing was capped. The final search reported a missing `.seikika/packages/meta-scoring` path but returned package-source matches.
