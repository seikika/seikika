---
name: seikika-authoring
description: Guides operators changing a Seikika portal so its checks, evidence and actions serve the software teams using them. Use when editing kinds, connectors, scorecards, actions, permissions or views in a repo with seikika.yaml or seikika.lock.
compatibility: Requires the seikika CLI pinned in the portal repo's seikika.lock. Pre-release skeleton; commands describe the planned CLI.
metadata:
  status: pre-release
---

# Seikika authoring loop

For a new standard or gate, identify the practice it protects, inspect the team's baseline, and choose the next improvement with its owners. [Project charter](https://seikika.com/philosophy/)

Work test-first. Pass the portal repo root as `workspace` to every `seikika-dev` MCP tool.

1. **Specify:** add or update the property ids the change affects in `spec/properties.md`.
2. **Red:** write failing tests first:
   - connector-record fixtures under `fixtures/` and CEL expectations in `tests/*.test.yaml`
   - `.fga.yaml` for permission changes
   - for actions: preview snapshots, a postcondition test (a `change` is observed on its base
     branch instead), and the failure cases (stale preview, executor success with the effect
     missing)
3. **Implement** in `seikika.config.ts` with `@seikika/manifest` if the repo has one, otherwise in
   `seikika.yaml` and the files it `include`s. Every new definition needs an
   `owner`. Follow the reference portal's patterns. For a self-service action, start from the
   README of `examples/federated-actions`: a repository's action and an org portal over many.
4. **Check:** run `validate`, then `test`. Use `explain_error` on any diagnostic; errors include a
   suggested fix.
5. **Plan:** run `plan` with `--base` set to the base revision's manifest, and read it with the
   `review-plan` skill. It compares local fixtures; a comparison against production is planned.
6. **PR:** open a pull request with the plan summary. Never merge it yourself. Review is routed to the
   owners of every touched definition.

In a Seikika source checkout with `openfga` installed, validate and test the
reference portal before comparing a change:

```sh
seikika validate examples/reference-portal
seikika test examples/reference-portal
```

For a new standards package in a portal that scores its own definitions (the `meta-*`
scorecards), meet those rules before the first report: each rule tested for both outcomes,
fixtures at every level, short scorecard titles, and evidence that lists kinds of file rather than
every file. [The checklist](https://github.com/seikika/seikika/blob/main/docs/design/package-author-sdlc.md#631-what-the-meta-scoring-rules-ask-of-a-new-package)

Never put secrets in code; reference them as `${secret:<name>}`. Never weaken a test to make it pass.
