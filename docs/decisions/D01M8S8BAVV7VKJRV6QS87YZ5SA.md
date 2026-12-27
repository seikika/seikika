---
id: D01M8S8BAVV7VKJRV6QS87YZ5SA
decided: 2026-12-01
---

# Review tooling when a file type enters maintained code

## Decision Outcome

The maintainer of a new language or file format records its scope, existing checks and open gaps in the repository coverage policy. The PR check compares the file types in the maintained scope to the merge base. An earlier experiment can establish feasibility while the first maintained use still needs a tooling decision. The check requires a review even when the recommendation catalog has no match.

## Decision Drivers

The pre-Ruff checkout and the first maintained Go SDK change reproduce the two discovery cases. Standalone CSS now has three enforced Stylelint rules with clean and broken controls. Reviewers evaluate the substance of a recorded decision and use the underlying tool runs for execution evidence. [Maintainer standard](../design/maintainer-sdlc.md#tooling-for-each-maintained-language-and-file-format) · [Replays](../../experiments/standards-coverage/README.md#would-this-have-caught-our-missed-languages)
