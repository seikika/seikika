---
id: D01M8Z37KA82CGE1RAC8NGHHBXZ
decided: 2026-12-03T23:30:00Z
---

# Fleet results are a file contract on a results branch

Status: proposed, very early and experimental. It waits until the Seikika core and the actions
framework are solid, and is not a downstream example to build on before then. Seikika consumes results from a fleet of GitHub Actions workers, such as a
GitHub Agentic Workflows central repository whose orchestrator dispatches one worker per target
repository, through a file contract rather than an orchestrator integration.

1. **The contract is the result.** A worker writes `fleet-result/v1` as `<repo>/<tool>.json`,
   beside the tool's SARIF, on a results branch in the central repository. Any driver that writes
   it is a source: gh-aw, a plain Actions matrix, another CI, or a person.
2. **The branch is the store.** Each worker commits only its own repository's directory, with a
   GitHub App token, or through gh-aw's `repo-memory` with `target-repo`. Scanning workers are plain
   Actions workflows dispatched by the gh-aw orchestrator, because gh-aw runs one agent job per
   engine at a time. Custom properties are a projection of a level, written back
   by the portal, because gh-aw rejects custom-property writes and a property keeps no history or
   evidence.
3. **The portal chooses the targets.** A missing, failed or stale result is a rule failure, and
   the orchestrator dispatches the failing repositories. No model selects them.
4. **No agent in the score.** Workers run tools in deterministic steps and end without starting a
   model. Agents read results to write assessments or propose fixes.
5. **The directory names the repository, and freshness is a commit.** A result counts for the
   repository whose directory holds it only if it names that repository, and it is current only
   at the inventory's default-branch commit.

The portal side runs today with `builtin:git-files` on a checkout of the branch
(`examples/github-fleet`). Reading the branch through the API, provenance checks against the
worker runs, and the shipped drivers are proposals G1–G7 in
[github-fleet.md](../design/github-fleet.md).
