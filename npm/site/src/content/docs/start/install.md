---
title: Install Seikika
description: Choose a current release or build the CLI and connector binaries from source.
sidebar:
  order: 2
---

Install the Seikika CLI to create, validate, test, and serve a portal. To score a repository in the [quickstart](/start/quickstart/), install the Workspace, Runner, and Assessments connectors as well.

## Run a portal

These docs describe [Seikika 0.7.0](https://github.com/seikika/seikika/releases/tag/v0.7.0), the current release. The release supplies prebuilt archives, shell and PowerShell installers, and checksum files for the CLI and each released first-party connector. Every portal needs `seikika-connector-assessments` beside the CLI, because Seikika declares the Assessments connector for every portal. To upgrade from an earlier release, see [Releases and upgrades](/start/versions/).

Install mise 2026.11.14 or later. Use a repository config to share the CLI and connector
versions with your team. Use the global install when you want the CLI available across
projects. [Mise installation](https://mise.jdx.dev/installing-mise.html)

The release targets Linux (glibc) and macOS on x86-64 and Arm64, and Windows on x86-64.

### Install for a repo portal

Work from the root of the repository you want to score. If it already has a mise config,
merge the entries from the starter into its `[tool_alias]` and `[tools]` tables. If it has
no mise config, download the example as `mise.toml`. [Starter mise config](https://github.com/seikika/seikika/blob/main/examples/repo-portal-starter/mise.example.toml)

```bash
starter=https://raw.githubusercontent.com/seikika/seikika/main/examples/repo-portal-starter
curl -fsSL "$starter/mise.example.toml" -o mise.toml
```

In PowerShell, run `curl.exe` with the full URL. Review the config before you trust it. Each alias points to
the Seikika release repository, and each `matching` value selects that app's archive.

```sh
mise trust
mise install
mise exec -- seikika --version
mise which seikika-connector-workspace
mise which seikika-connector-runner
mise which seikika-connector-assessments
```

The version should match the CLI pin in the config, and each `mise which` command should print the path
to a connector. Commit the config to share the pins. Once your portal manifest
is in `.seikika/`, check that the CLI can find its connectors.

```sh
mise exec -- seikika doctor .seikika
```

For the manifest that `seikika init` writes, the output starts with these lines:

```text
ok      connector workspace (builtin:workspace)
ok      connector seikika (builtin:runner)
ok      connector seikika-assessments (builtin:assessments)
```

The `seikika` connector uses the Runner to describe the portal's own configuration. The `seikika-assessments` connector reads the portal's assessment files. `mise exec --` makes the project's tools
available for one command. To use plain `seikika` commands, activate mise in your shell.
[Mise shell setup](https://mise.jdx.dev/shell-setup.html)

### Install the CLI globally

Copy the `[tool_alias]` and `[tools]` tables from the starter config into your global mise config, usually `~/.config/mise/config.toml`. Then, in a terminal outside any project with its own Seikika pin, install and check the tools.

```sh
mise install
mise exec -- seikika --version
mise which seikika-connector-assessments
```

## Install a connector

Choose a connector and check its prerequisites and record kinds in the [connector directory](/connectors/).

If the manifest contains `package: builtin:NAME`, install the `seikika-connector-NAME`
executable. The starter mise config above includes the Workspace, Runner, and Assessments connectors.
To add another connector, such as `builtin:github`, add entries like these and use the
same version as the CLI.

```toml
[tool_alias]
seikika-connector-github = "github:seikika/seikika"

[tools]
seikika-connector-github = { version = "0.7.0", matching = "seikika-connector-github-" }
```

Review the updated config, run `mise trust` and `mise install`, then run
`mise exec -- seikika doctor .seikika`. Use the directory containing `seikika.yaml` if
your manifest lives elsewhere. Mise puts the installed connectors on the command's `PATH`.
Seikika also looks beside the CLI and in `SEIKIKA_CONNECTORS_DIR`.

## Build from source

Install Git, Rust through rustup, a native linker, and the Node.js and pnpm versions pinned by the checkout. On Linux, install a C compiler and build tools, such as `build-essential` on Debian or Ubuntu. On macOS, install the Xcode Command Line Tools. On Windows, use a Rust-supported C++ toolchain and run the shell examples in a Unix-compatible environment such as WSL. [Git setup](https://git-scm.com/book/en/v2/Getting-Started-Installing-Git) · [Rust setup](https://www.rust-lang.org/tools/install) · [Pinned development tools](/start/run/#set-up-the-checkout)

From a directory where you can create a checkout, run these commands in Bash. To build the 0.7.0 release instead of the latest source, add `--branch v0.7.0` to the clone command.

```bash
git clone https://github.com/seikika/seikika.git seikika-source
cd seikika-source
pnpm install --frozen-lockfile
pnpm build
cargo build --locked -p seikika-cli \
  -p seikika-connector-workspace \
  -p seikika-connector-runner \
  -p seikika-connector-assessments
export PATH="$PWD/target/debug:$PATH"
seikika --version
```

Rustup selects the toolchain pinned by `rust-toolchain.toml`. The last command prints the CLI version. The path change applies to this shell. If you open another terminal, add the checkout's absolute `target/debug` path again.

The build includes the two connectors Seikika declares in every portal. `seikika-connector-runner` describes the portal itself, and `seikika-connector-assessments` reads its assessment files. If either binary is missing, a report stops with `cannot start seikika-connector-…`. Releases before 0.7 read assessment files with the Workspace connector and have no `seikika-connector-assessments`.

To build a different first-party connector, run `cargo build --locked -p seikika-connector-NAME` in the source checkout, replacing `NAME` with the connector name. For details about changing Seikika itself, see [Run Seikika locally](/start/run/).

## Version and setup checks

- See the [release and upgrade guide](/start/versions/) for compatibility, release notes, and rollback checks.
- See [Gate pull requests](/operators/ci/) for the action configuration and the CLI-only workflow.
- If a setup command fails, check [installation and scoring problems](/start/troubleshooting/#installation-and-scoring).
