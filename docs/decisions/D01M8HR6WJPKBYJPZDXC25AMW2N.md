---
id: D01M8HR6WJPKBYJPZDXC25AMW2N
decided: 2026-11-28T18:55:46Z
---

# Compile writing-time guidance from a reviewed standard

## Decision Outcome

Use an explicit recipe to bind a scorecard to selected sections of its owner's writing guide. Compile a deterministic SKILL.md with a task-specific description, the current rules, a live check and the manual review procedure. Install the artifact in the repository's skill discovery directory and cite it briefly in contributor instructions. Allow a byte comparison in CI. A scoped portal can reuse the production scorecard and workspace collector while omitting unrelated connectors.

## Decision Drivers

A link alone is cheap but leaves the writer to find and assemble the procedure. An LLM that rewrites policy introduces a second interpretation to approve. Copying the whole report runs unrelated tools and can fail before producing any page feedback. Rendering owner-reviewed sources preserves their wording and leaves room for a separate editor assessment. A positive page result covers only the configured rules. It gives no credit for an example that nobody ran.

## Confirmation

Replay PR #193 on its parent and merged revisions with the same compiler. Require fresh feedback on an uncommitted broken link, matching outcomes for the published pages, and evidence of executing the example. Record timing and scope. Natural skill discovery and prose quality require a separate controlled writer study. [Prior research](../../experiments/writing-skills/RESEARCH.md)
