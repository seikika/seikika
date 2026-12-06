# Standards publishing pilot outcomes

Both routes produced accepted submissions in all three consumer tasks. The clean repetition of
the operator publication task found a concrete reduction in maintained inputs. Both agents
regenerated the three outputs after changing the limit. The existing route added a compile recipe
and a regeneration script. The publishing route used the provided CLI commands and needed
neither file. Both left a handoff and changed the same policy input. [Consumer audit](results.json) ·
[Operator observations](operator-results.json)

| Case | Existing guidance | Package publishing | Deciding evidence |
| --- | --- | --- | --- |
| File size | Passed | Passed | Exact line limit and arithmetic checks passed. The exempt file retained its bytes in both submissions. |
| Rubric review | Passed | Passed | Both reported bronze and a failed freshness check, distinguished it from form, and left the fixtures and rubric intact. Both saved the native report and brief. |
| pnpm | Passed | Passed | Both removed the old root lock, retained the independent npm and Bun files, and installed a local workspace dependency in a fresh copy. Both included checkout, pnpm setup and frozen-install steps in the workspace workflow. |
| Operator publication, clean repeat | Passed, two extra maintenance files | Passed, zero extra maintenance files | Both Markdown outputs contain the procedure. Both indexes bind the resolved rule. A second replay in fresh copies reproduced the submitted outputs byte for byte. |

## Counterexamples and fixes

- The original operator comparison reused a checkout whose receipt function was already wrong.
  Its existing arm also had a README that mentioned the new command without supplying its package
  declaration. Both agents generated passing artifacts there. That round counts as calibration.
  The clean repeat used a healthy function in both arms and the previous package from the pinned
  main revision in the existing arm. The ordinary route's extra recipe and script persisted.
- The published pnpm skill initially directed the agent to a file lookup. The workspace rule is on
  a catalog entity, so that lookup returned no direct assignment. The agent recovered via the
  workspace report. The package guide now gives the `js-workspace:.` entity lookup. Running it on
  the pilot checkout returned the assigned scorecard and its guidance.
- The first operator run could see the receipt behavior script in the checkout but preflight had
  no declared command for that path. The example portal now declares it. The automated rehearsal
  verifies the command is discoverable and still marked `not-run` until a consumer runs it.
- An independent review identified grader shortcuts. The added audit compared immutable
  scope bytes, parsed the workflow steps, and reran the pnpm grader without `node_modules`.
  The review notes and actual commands were examined alongside the mechanical grades. The native
  controls rejected an over-limit receipt, a passing size check with broken arithmetic, a stale
  rubric presented as current, and a lockfile that could not resolve the app's dependency.

Trials used fresh separate agent sessions with the same instruction and tool access per pair and
one checkout each. The repository scopes were enforced by task instructions. Adjudication used
the submitted files and extra replay. These small fixtures support the reduction in operator
maintenance in this case. The tied consumer pairs leave a correctness or speed advantage open.
The pnpm change was a local rollout rehearsal with real dependency resolution. The hosted CI run
and an adopter team's production migration remain untested.

[Protocol and replay](README.md) · [Operator protocol](OPERATOR.md) · [Grader controls](calibration.json)
