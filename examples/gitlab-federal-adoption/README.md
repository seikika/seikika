# Adopt federal standards in a GitLab team

The [walkthrough](story.md) starts with a federal portal scanning a GitLab group. It follows one
team adopting the same package, extending the repository kind, and catching up with a new release.

Build the CLI and install Chromium using the repository's pinned tools. With Docker available,
run these commands from the Seikika checkout.

```sh
pnpm install --frozen-lockfile
pnpm build
cargo build --locked -p seikika-cli -p seikika-connector-runner -p seikika-connector-assessments
pnpm --filter @seikika/astro-report exec playwright install chromium
scripts/gitlab/harness.sh up
EXAMPLE_REPORT_OUT=/tmp/federal-adoption python3 -B examples/gitlab-federal-adoption/acceptance-gitlab.py
```

Open each checkpoint's `federal/index.html` and, after adoption, `team/index.html`. Beside
each report are the exact portal manifest and the machine-readable snapshot. The team checkpoints
also save the generated agent skill. The GitLab acceptance job uploads the same directory.

The script writes fixture repositories and a standards repository to the disposable loopback
harness. It checks real GitLab group, branch, repository tree, commit and file operations. The
browser test checks the rendered snapshots at desktop and mobile widths.

[Shared standards design](../../docs/design/federated-storage.md#shared-standards) ·
[Scanner](scan.py) · [Acceptance replay](acceptance-gitlab.py)
