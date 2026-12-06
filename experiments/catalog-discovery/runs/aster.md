First, restore the installed `rule-quality` rubric and use it to review whether passing a rule advances its stated goal. `seikika describe portal .seikika` lists seven rubrics. None targets `Rule`, although `packages/meta-scoring/fragments/catalog.yaml:949–994` defines `review-rule` around a current `rule-quality` assessment. Saved reviews preserve judgments about intent, gaming, fixes and thresholds, but their freshness against an installed rubric is unknown.

One finding shows why this matters. The saved `cites-everything` review reports that appending `https://example.com` to every reason can earn gold without supplying evidence (`.seikika/assessments/rule-quality/rule/seikika/meta-assessment/cites-everything.yaml:20–35`). That is a concrete counterexample to recheck. I did not observe a current scoring run.

A cheap observation would change the priority. If the intended deployment’s portal inventory contains a `Rule` rubric with equivalent criteria and a current review tied to it, investigate the citation finding first.

Six desk commands used.
