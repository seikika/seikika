---
date: 2026-12-06
---

# Standards publishing and charter review

Reviewed the [project charter](../../npm/site/src/content/docs/philosophy/index.md) and the [standards publishing proposal](../design/standards-publishing.md) on Linux at `5a424be0` plus the working-tree edits, with Seikika 0.6.0 built from source.

- Ran `seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/philosophy/index.md` from the root. The charter passed all six `maintainer-site` rules. The configured `writing-quality` rubric returned `not-applicable` for this page.
- Ran `seikika skills compile .seikika/writing-skill.json --check .agents/skills/write-seikika-docs/SKILL.md`. The installed writing skill matched regenerated output.
- Ran `python3 examples/standard-skill-consumer/verify.py packages/file-size` from the root with the source CLI and connectors. The fixtures passed. The rehearsal detected an over-limit file and caught the arithmetic defect with the consumer assertion while the size check still passed. It also distinguished an exempt file from an absent one and detected stale guidance after either a local limit or a publisher guide change.
- Built the production site with `pnpm docs:build` using Node 24.22.3. Opened the homepage and charter in Chromium 156 against both the Astro development server and the production output. Both fit at 1280, 390, and 320 pixels with JavaScript off and reduced motion enabled. Tab and Enter reached the charter from the home page. Nine linked routes or anchors resolved, including the federation evolution simulator page. The browser check covered navigation and rendering, with the simulator interaction outside its scope.
- Ran preflight and the repository report against `.seikika` with the workspace and maintainer connectors. Preflight assigned the charter to the `maintainer-site` scorecard on the `docs` track and found no campaign or consumer check for that page. All applicable rules passed for the edited `maintainer-docs`, `maintainer-agent-doc`, and `maintainer-site` subjects. The full ratchet remained incomplete. In the scoped run the only regression reported at repository level was the CI security scorecard dropping to silver because its lint results were unavailable.

Traced the proposed publishing flow against the [skill compiler](../../crates/seikika-cli/src/authoring.rs), [preflight implementation](../../crates/seikika-cli/src/authoring/preflight.rs), [reference renderer](../../crates/seikika-cli/src/report.rs), and [vendoring implementation](../../crates/seikika-cli/src/install.rs). Read the public documentation for the precedents cited in the proposal. The rehearsal verifies the existing file-size workflow. The proposed publishing flow and its effect on author effort and agent discovery are open for a pilot.
