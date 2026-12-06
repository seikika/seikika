---
date: 2026-12-05
pr: 377
commit: 640b21be9a
---

# Assessment trust, step 6: a rubric for skills

`skill-quality` (D01M92J9CE7BXAQVSM820PZ8EY6, [assessment-trust.md](../design/assessment-trust.md)
§6.3) was calibrated before any skill was reviewed with it.

| Check | Result |
|---|---|
| Nine cases in `.seikika/calibration/skill-quality/`, written before any run, with a pass and a fail for each criterion (five expected fails) | `seikika assess calibrate .seikika` reports no set problems |
| Two runs by fresh agents that were given only the calibration brief and told not to open the case files, as `claude-code#skill-quality-reviewer` | Agreement 1.0, fail recall 1.0, stability 1.0: qualified |
| What that measures | Less than it looks. Perfect agreement on nine short cases says the cases are easy, not that the assessor is good: they don't separate a careful reviewer from a lenient one. Borderline cases (a trigger that overlaps a sibling on one task; a step that works only from one directory) are the next addition. That the agents did not read the case files rests on their instructions, which is the convention §6.2 names |
| `crates/seikika-connector-workspace` `reads_a_focused_skill` | The new skill `hash` is 12 hex digits and changes when only `evals/evals.json` changes |
| `seikika test .seikika` | 220 passed, including `review-skill` on the fixtures: a gap-free current review at silver, one with a gap at bronze, an unreviewed skill `missing` |
| `python3 scripts/test-assessment-pr.py` | 8 tests pass with the `calibration` check and route |
| The same agents then reviewed four operator skills, with quotes | `assess-findings` passes all four criteria. `report` and `validate` fail `evals-discriminate`: neither has an `evals/evals.json`. `assess-calibrate`, written in step 5, fails `routes-precisely`: its description promises help "before adding cases or bars to a rubric's calibration", which its body never gives. The findings stay open for their owner; this change does not fix the skills it reviewed, so the reviews stay current |
| `seikika assess check .seikika --skip runner,github-actions` | Exit 0; the four reviews are fresh, quote what they cite, and carry `assessorId` `claude-code#skill-quality-reviewer` with `qualified: true`. The other 59 skills are `missing` |
| The disk filled during the build (the linker died with a bus error) | Clearing `target/debug/incremental` freed 19 GB; nothing in the working tree was truncated |
| `meta-assessment` on the four reviews | `report`'s review stopped at bronze: `cites-everything` and `cites-for-findings` listed two verdicts that quoted `SKILL.md` verbatim but whose reasons named no file, because `uncited` looked only at the reason. A verdict with quotes now counts as cited (unit test `a_quoted_verdict_is_cited_even_when_its_reason_names_no_file`); the review reaches gold |
| `scripts/check-generated.sh` after the commit | Failed on YAML formatting: it checks tracked files only, and the agents' four reviews and two runs were untracked when it passed before the commit. `yamark format` needed two passes on them to settle. A follow-up commit formats them; `assess check` and `assess calibrate` give the same results after it |
| `cargo test --workspace --no-fail-fast` | 784 passed, 1 failed: `confine::tests::a_confined_connector_cannot_read_a_sibling`, which needs a non-root user and fails in this root container on `main` too |
| `seikika validate examples/reference-portal`, `scripts/validate-parity.py`, the reference portal's `validate.py` and `reference.py --check` | 0 errors; 50 checks, 0 mismatches; 0 errors; 0 assertions failed. `fga` is not installed here, so `fga model test` did not run (nothing in `authz/` changed) |
