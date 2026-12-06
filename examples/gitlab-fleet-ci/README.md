# Audit CI across a GitLab group

Start with the [operator walkthrough](story.md). Replay its three projects without credentials:

```sh
target/debug/seikika validate examples/gitlab-fleet-ci
target/debug/seikika test examples/gitlab-fleet-ci
target/debug/seikika report examples/gitlab-fleet-ci --fixtures -o web --out /tmp/fleet-ci
```

Open `/tmp/fleet-ci/index.html`. The campaign should show one of three projects meeting its target.
The GitLab connector supplies project facts. The [standard](standard.yaml) scores both the
organization inventory and a [working-copy preview](preview.py). GitLab CI Lint performs the check.

To run the integration check against a disposable GitLab CE instance, build the CLI and
GitLab connector, start `scripts/gitlab/harness.sh up`, then run
`python3 examples/gitlab-fleet-ci/acceptance-gitlab.py`. It creates a private group and
subgroup, checks the scores, previews a working-copy fix, commits it and reads the served
report. Set `EXAMPLE_REPORT_OUT` to keep its final static report.

[Fact source choices and operating limits](sources.md) ·
[Agent handoff protocol and result](../../experiments/gitlab-fleet-ci/README.md)

[How Seikika reads GitLab](../../docs/design/forges.md)

To decide whether **every expected project** has current evidence, run the
[opt-in coverage check](../../experiments/gitlab-fleet-ci/coverage/README.md).
It compares this report with a roster supplied by the operator's provisioning or
reviewed Git policy. The walkthrough includes a native CI comparison and the case
where dropping a project silently improves the apparent fleet result.
