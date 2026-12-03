---
# Sketch, not run: see examples/github-fleet/README.md. Lives in the central fleet repository
# (acme/seikika-fleet). It asks Seikika which repositories need a scan, then dispatches a worker
# for each, at most 20 per run.
on:
  schedule: daily
  workflow_dispatch:

permissions:
  contents: read

steps:
  - name: Check out the fleet's results branch beside the portal
    run: git fetch --depth 1 origin memory/seikika-fleet && git worktree add results-branch FETCH_HEAD
  - name: Ask Seikika which repositories have no current result
    env:
      GITHUB_APP_ID: ${{ vars.FLEET_APP_ID }}
      SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY: ${{ secrets.FLEET_APP_PRIVATE_KEY }}
    run: |
      seikika report portal -o failures |
        jq -r '[.[] | select(.scorecard == "fleet-zizmor" and
                 (.rule == "has-result" or .rule == "result-current" or .rule == "run-completed"))
               | .entity | sub("^repository:"; "")] | unique | .[:20] | .[]' \
        > /tmp/gh-aw/agent/targets.txt

safe-outputs:
  dispatch-workflow:
    workflows: [seikika-fleet-worker]
    max: 20
---

# Fleet orchestrator

`/tmp/gh-aw/agent/targets.txt` lists the repositories Seikika found without a current, completed
zizmor result, one `owner/repo` per line, at most 20.

For each line, dispatch `seikika-fleet-worker` with `target_repo` set to that repository and
`correlation_id` set to `${{ github.run_id }}`. Dispatch nothing else, and don't reorder or filter
the list. Then summarize how many repositories you dispatched.
