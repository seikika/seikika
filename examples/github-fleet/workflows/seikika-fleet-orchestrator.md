---
# Sketch, not run: see examples/github-fleet/README.md. Lives in the central fleet repository
# (acme/seikika-fleet). It asks Seikika which repositories need a scan, then dispatches a worker
# for each, at most 20 per run.
on:
  schedule: daily
  workflow_dispatch:

permissions:
  contents: read

# The results branch is fetched with the checkout's token: the agent job keeps no git
# credentials, so a plain `git fetch` would fail in a private repository.
checkout:
  fetch: ["memory/seikika-fleet"]

steps:
  - name: Install Seikika
    uses: seikika/seikika/actions/setup@v0.2.1
    with:
      seikika-version: 0.2.1
  # actions/setup installs the CLI, workspace and runner connectors. The portal's `fleet`
  # connector also needs seikika-connector-git-files from the same release.
  - name: Put the results branch beside the portal
    run: git worktree add portal/results-branch origin/memory/seikika-fleet
  - name: Ask Seikika which repositories need a scan
    env:
      GITHUB_APP_ID: ${{ vars.FLEET_APP_ID }}
      SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY: ${{ secrets.FLEET_APP_PRIVATE_KEY }}
    run: |
      mkdir -p /tmp/gh-aw/agent
      # Missing, failed, misnamed or stale results. A random 20 a day keeps repositories that
      # fail every run from crowding out the rest.
      seikika report portal -o failures |
        jq -r '[.[] | select(.scorecard == "fleet-zizmor" and
                 (.rule == "has-result" or .rule == "run-completed" or
                  .rule == "names-its-repository" or .rule == "result-current"))
               | .entity | sub("^repository:"; "")] | unique | .[]' |
        shuf -n 20 > /tmp/gh-aw/agent/targets.txt

safe-outputs:
  dispatch-workflow:
    workflows: [seikika-fleet-scan]
    max: 20
---

# Fleet orchestrator

`/tmp/gh-aw/agent/targets.txt` lists the repositories Seikika found without a current, completed
zizmor result, one `owner/repo` per line, at most 20.

For each line, dispatch `seikika-fleet-scan` with `target_repo` set to that repository and
`correlation_id` set to `${{ github.run_id }}`. Dispatch nothing else, and don't reorder or filter
the list. Then summarize how many repositories you dispatched.
