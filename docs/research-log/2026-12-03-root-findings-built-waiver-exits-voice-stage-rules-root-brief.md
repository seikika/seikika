---
date: 2026-12-03
pr: 356
commit: af3ab5be95
---

# Root findings built: waiver exits, voice, stage rules, root brief

[design/root-findings.md](../design/root-findings.md) §7 lists where the build differs from the
proposal (D01M8Z2FXGPT86NTKBEAVKGYMW1).

**`release.yml`.** zizmor 1.32.0 `--offline` on the patched workflow and the new
`.github/actions/install-dist/action.yml` reports no findings (4 ignored, 12 suppressed).
actionlint 1.7.12 reports the same four shellcheck notes before and after the patch (SC2129 ×2,
SC2086 ×2 in the untouched `gh release create` step). The five dist 0.34.0 archive sums come from
the release's `.sha256` files. CI's new step checks that every pinned dist download matches
`cargo-dist-version`: it found v0.34.0 = v0.34.0 locally. The pull request rehearsed the
five-runner build with a temporary `pr-run-mode = "upload"`, removed before merge: the pinned dist
downloaded, passed its SHA-256 check and installed on all five runners.

**Waivers.**
- `crates/seikika-cli/tests/ratchet.rs` pins a waiver that holds, then lapses when its pinned
  file changes and again past its expiry. Each time the ratchet exits 1, and stderr names the
  waiver.
- Four new failing-manifest cases pin the validator: no `expires`, mitigated without mitigations,
  an unknown mitigation rule, and a pin that is not a digest.
- Five `meta-waiver` fixture tests decide each rule both ways, with unknown when there are no
  results.

**Stages.**
- `references:` was taken from the `beyond-one-reference` reasons in the 27 committed stage
  assessments. The 13 stages that passed each declare two or more. The 13 that failed declare
  fewer than two, and so does `user/discover`, judged unsure, because its assessor found only the
  reference portal. So the new rule agrees with every committed pass and fail.
- `sdlc-stage/has-exit-check` fails exactly the 8 stages with an empty `checks:`. All 8 failed
  `executable-exit`. The other 6 that failed it list checks, and stay with the narrowed
  criterion.
- Six stage assessments had no `rubricHash`. Each held verdicts for all six criteria of the
  rubric at b2075a16…, so they are pinned to it and read as stale, not invalid.
- `seikika assess brief portal:seikika --skip runner,github-actions` reports
  `sdlc-stage-quality → SdlcLayer: siblings agree on 5% of (parent, criterion) pairs`. That is
  close to §3.1's hand count of 1 in 24, measured over 21 assessed stages on the 5 remaining
  criteria.

**Voice.** `seikika rebellion assignments` loads the committed charter. The journal is empty.
`seikika rebellion identity` returns `unix:0` in this container, so no case was recorded (§7).

**Docs.** The waiver example on the operators standards page uses the fields the schema now
requires. The same shape is validated in `ratchet.rs`.
