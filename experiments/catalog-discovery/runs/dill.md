Restore the `rule-quality` rubric first. The installed `review-rule` scorecard explicitly relies on it (`packages/meta-scoring/fragments/catalog.yaml:949–953`), but `seikika describe portal .seikika` lists seven rubrics and none targets `Rule`. The portal therefore lacks a current rubric for judging whether a rule rewards its intended behavior.

A saved review shows why that matters. `.seikika/assessments/rule-quality/rule/seikika/meta-assessment/cites-for-findings.yaml:16–23` fails `hard-to-game` because citing an unrelated existing file satisfies the rule. That finding warrants investigation. Its stored rubric hash cannot establish currency while the rubric is absent. Live scoring was unobserved.

A cheap check would be to run `seikika assess brief rule:seikika/meta-assessment/cites-for-findings --portal .seikika`. If it returns current questions covering intent and gaming, investigate why the portal inventory omits their rubric before changing the package.

Eight desk commands. Broad listings hit the output cap, and one guessed vendor path was absent. A targeted inventory returned the rubric list.
