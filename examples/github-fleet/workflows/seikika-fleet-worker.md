---
# Sketch, not run: see examples/github-fleet/README.md. Lives in the central fleet repository
# (acme/seikika-fleet) and is dispatched once per target repository by the orchestrator. Use this
# gh-aw worker when a run also needs an agent; for scanning alone, seikika-fleet-scan.yml is simpler.
on:
  workflow_dispatch:
    inputs:
      target_repo:
        description: Repository to scan (owner/repo)
        required: true
        type: string
      correlation_id:
        description: The orchestrator run that dispatched this worker
        required: true
        type: string

run-name: "fleet ${{ inputs.target_repo }} (${{ inputs.correlation_id }})"

permissions:
  contents: read

# gh-aw queues a workflow's dispatched runs in one group (`queue: max`), and runs one agent job
# per engine across all workflows; these scan steps run inside the agent job. Key both groups on
# the target so workers for different repositories run side by side (reference/concurrency.md).
# `job-discriminator` has no effect on a workflow_dispatch-only workflow.
concurrency:
  group: seikika-fleet-${{ inputs.target_repo }}
engine:
  id: copilot
  concurrency:
    group: gh-aw-copilot-fleet-${{ inputs.target_repo }}

# The target is checked out read-only with an App token scoped to the acme installation.
checkout:
  repository: ${{ inputs.target_repo }}
  current: true
  github-app:
    client-id: ${{ vars.FLEET_APP_CLIENT_ID }}
    private-key: ${{ secrets.FLEET_APP_PRIVATE_KEY }}
    owner: acme
    # Every repository in the installation; narrowing this to the one target is unverified.
    repositories: ["*"]

tools:
  # Results go to a branch of the central repository, one directory per repository and one file
  # per tool, so concurrent workers never write the same file.
  repo-memory:
    branch-name: memory/seikika-fleet
    target-repo: acme/seikika-fleet
    file-glob: ["**/*.json", "**/*.sarif"]
    allowed-extensions: [".json", ".sarif"]  # the default list leaves out .sarif
    max-file-size: 1048576
    max-file-count: 10  # per commit: this run writes two files
    max-patch-size: 1048576  # the maximum: a larger SARIF can't be saved here
    github-app:
      client-id: ${{ vars.FLEET_APP_CLIENT_ID }}
      private-key: ${{ secrets.FLEET_APP_PRIVATE_KEY }}
    validation:
      json-schemas:
        - file: "**/zizmor.json"
          schema:
            type: object
            required: [schema, repository, commit, tool, run, status, finishedAt]
            properties:
              status: {enum: [completed, failed]}

steps:
  - name: Install the pinned tool
    run: pipx install zizmor==1.32.0
  - name: Run zizmor at the checked-out commit
    env:
      REPO: ${{ inputs.target_repo }}
      RUN_URL: ${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}
    run: |
      set -u
      # The result directory is the lowercased name, as githubOrg lowercases identities.
      out="/tmp/gh-aw/repo-memory-default/$(printf %s "${REPO#*/}" | tr '[:upper:]' '[:lower:]')"
      mkdir -p "$out"
      commit=$(git rev-parse HEAD)
      status=completed error=null
      # zizmor exits non-zero when it reports findings; only a missing SARIF document is a failure.
      zizmor --offline --format sarif . > "$out/zizmor.sarif" || true
      if ! jq -e '.runs' "$out/zizmor.sarif" > /dev/null 2>&1; then
        status=failed error='"zizmor produced no SARIF"'; rm -f "$out/zizmor.sarif"
      fi
      # Severity is zizmor's own `zizmor/severity` property, as Seikika's SARIF slot reads it.
      summary=$([ "$status" = completed ] && jq -c '[.runs[].results[]] |
        map(. + {open: ((.suppressions // []) | length == 0)}) |
        {active: map(select(.open)) | length,
         suppressed: map(select(.open | not)) | length,
         high: map(select(.open and .properties["zizmor/severity"] == "High")) | length,
         medium: map(select(.open and .properties["zizmor/severity"] == "Medium")) | length,
         low: map(select(.open and .properties["zizmor/severity"] == "Low")) | length}' \
        "$out/zizmor.sarif" || echo null)
      jq -n --arg repo "$REPO" --arg commit "$commit" --arg status "$status" \
        --argjson error "$error" --argjson summary "$summary" \
        --argjson run '${{ github.run_id }}' --argjson attempt '${{ github.run_attempt }}' \
        --arg url "$RUN_URL" --arg at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" '
        {schema: "seikika.com/fleet-result/v1", repository: $repo, commit: $commit,
         tool: {name: "zizmor", version: "1.32.0", command: "zizmor --offline --format sarif ."},
         run: {id: $run, attempt: $attempt, workflow: "seikika-fleet-worker", url: $url},
         status: $status, finishedAt: $at}
        + (if $status == "completed" then {summary: $summary, sarif: "zizmor.sarif"} else {error: $error} end)' \
        > "$out/zizmor.json"
  - name: Skip the agent; nothing here needs judgement
    run: echo '{"type":"noop","message":"deterministic scan"}' >> "$GH_AW_SAFE_OUTPUTS"
---

# Fleet worker

Scan ${{ inputs.target_repo }} with zizmor and record the result. The deterministic steps above do
all of the work and end the run before the agent starts.
