---
date: 2026-12-03
pr: 341
commit: e5f4fcf8a8
---

# A rubric for rubrics, and the meta-standards for tracks, campaigns and cost

D01M8XJEK8YFTC5R51AKQA6P33X was built and run on this repository. `assessment-quality` and
`review-assessment` are removed, together with 385 committed assessment reviews and six assessments
of the removed rules. `rubric-quality` and `review-rubric` replace them.

**The recursion stops after one step, as measured.** An independent agent briefed each of the eight
rubrics with `seikika assess brief` and wrote eight `rubric-quality` assessments, one of them of
`rubric-quality` itself. After writing, it re-ran the brief for `rubric-quality`: the subject hash
was unchanged (`a85b19b4d528`), and only unhashed facts moved (`assessments` 0 → 8). On two more runs,
`seikika assess check .seikika --skip runner,github-actions` reported
`rubric-quality: 8 fresh, 0 stale, 0 missing`, and no subject of another rubric went stale. The property is pinned by `model.rs` `assessing_a_rubric_leaves_its_hash_alone`: an assessment
of a rubric moves its unhashed counts, never the `hash` its subject is pinned to. Seven
rubrics fail a criterion and `writing-quality` passes. The verdicts and findings are in
[meta-standards.md §3.13](../design/meta-standards.md).

**Merged with #343 (D01M8XH5HSWCWZE1TZ53R3AHZA9), which built a seven-criterion `rubric-quality` in
parallel.** The merged rubric has six criteria. A second independent assessor re-checked the eight
rubrics, starting from both earlier assessments' verdicts. It changed seven verdicts, six of them
`stable-subject`, which now also fails when the hash misses what a criterion reads. `assess check`
reported 8 fresh, 0 stale, 0 missing twice, and the subject hash of `rubric-quality` was unchanged
by writing its own assessment (`517c61110f87`).

**Cost, measured as committed assessments × criteria.** Before the change, a full refresh of
`assessment-quality` cost 1,540 verdicts, more than the 1,168 of `rule-quality`, the rubric it
mostly reviewed. `rubric-quality` costs 32. `meta-rubric/within-budget` (400) flags `rule-quality`,
and so does `rubric-quality/right-grain`: two checks, one deterministic and one judged, reach the
same verdict.

**The ratchet accepted seven intended new findings** (`--update --accept meta-kind,meta-rubric,meta-scorecard`):
- `Product` has 53 non-computed fields against a budget of 30;
- `rule-quality` is over its verdict budget;
- the three acme reference-portal scorecards have no track. They are left as they are, because the
  reference portal's `expected/` outputs are byte-exact;
- `vs-backstage-capabilities` and `vs-backstage-security` hold 13 and 8 rules at one level, against
  a limit of 7.

`health-campaign` reads the date, so it is advisory. Advisory cards are kept out of
`.seikika/results.json` (`report.rs`, `advisory`), so a day passing can't make the baseline stale.

**Checks run:**

| Check | Result |
|---|---|
| `cargo build`, `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --no-fail-fast` | 640 passed, 1 failed: `seikika-api` `confine::a_confined_connector_cannot_read_a_sibling`, which cannot hold when the tests run as root (this container). The crate is untouched |
| `seikika validate .seikika` | Pass |
| `seikika test .seikika` | 199 passed, including 14 new meta-standards cases |
| `seikika test` on the ten example portals that include `meta-scoring`, and the starter | Pass (run by the delegate reviewer) |
| `python scripts/validate-parity.py` | 43 checks, 0 mismatches |
| `pnpm check:coupling` | 0 findings |
| `yamark format --check` on the touched YAML | Pass |
| `scripts/check-generated.sh` | Pass after `--write`; `STANDARD.md` was regenerated |

**Not checked:** the reference portal's `fga model test`, because there is no OpenFGA binary here.
Mise could not be installed (mise.run and github.com release downloads returned 403), so the tools
were installed with uv, npm and `go install` at the pinned versions instead.

An independent delegate review (Open Code Review rules, read-only) of the staged change found one
must-fix (the baseline, fixed by the update above) and three should-fixes:
- orphaned assessments: removed;
- a date-dependent fact in the baseline: not one, as above;
- routing for `assessment-quality` in the assessment queue and `seikika-connect`: kept on purpose as
  the opt-in the decision names.

It also found four nits, all fixed: a `days >= 0` guard on the campaign rules, one shared
rubric-hash helper, the `milestones` description, and a README note on the `track` parameter.
