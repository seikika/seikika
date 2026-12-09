---
name: init
description: >-
  Creates a new Seikika portal manifest with first-party connectors and standards packages.
  Use after auditing a repository to choose its first checks or set up a shared catalog.
---

# seikika init

For first adoption, [audit the repository](https://seikika.com/start/quickstart/#audit-your-repository) before running the wizard. Choose connectors and standards for the evidence the team actually needs. [Project charter](https://seikika.com/philosophy/)

1. Run `seikika init` from the checkout root. Pass a directory to change the destination from `.seikika`.
2. Choose connectors and standards packages by number or name. `--yes` accepts Workspace with its Markdown link check and the `meta-scoring` package. Enter `none` at the package prompt to skip all packages.
3. Provide provider credentials through the environment named in the connector guide. Review `seikika.yaml` and follow the printed guide for each selected dependency.
4. Run `seikika install` on the portal if you selected packages. Commit `seikika.lock` with the manifest. Run `seikika validate` and `seikika doctor` against the new directory.

```bash
seikika init
seikika init portal --yes
```

For an existing check that prints SARIF, run `seikika init --ratchet-sarif '["COMMAND","ARG"]'`
from the repository root. Review the generated manifest and pinned GitHub workflow. Use the
printed connector versions and install the check's tools both locally and in CI. Run the printed
baseline command and commit the reviewed results. [Ratchets guide](https://seikika.com/operators/ratchets/#start-with-a-check-you-already-run)

The command exits with status 2 when input ends before setup finishes or a manifest already exists. Edit an existing portal in place using its normal operator workflow.

Treat a shared portal's repository as privileged infrastructure. Anyone with read access can see its configuration and plan output.
