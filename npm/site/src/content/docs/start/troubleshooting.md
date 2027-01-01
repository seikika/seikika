---
title: Troubleshoot Seikika
description: Diagnose install, baseline, portal startup, authentication, and connector failures.
sidebar:
  order: 7
---

Start with the error you saw. After each repair, rerun the command that failed. If it still fails, keep the output from both runs so you can see what changed.

## Installation and scoring

### Mise setup

Run these checks from the root of the checkout whose mise config you want to use.

| Symptom | Check | Recover |
|---|---|---|
| Your shell cannot find `mise` | Run `mise --version` in that shell. | Install mise 2026.11.14 or later and add it to your shell's `PATH`. [Mise installation](https://mise.jdx.dev/installing-mise.html) |
| Mise reports an untrusted config | Check the config path in the error. | Review that file, run `mise trust` from its directory, then retry `mise install`. |
| Mise cannot find a release archive | Check the pinned version, your platform, and the release's assets. | Choose a published version with the right assets or [build from source](/start/install/#build-from-source). |
| A tool is missing or the version is wrong | Run `mise ls --current` to see which config supplies the pin. Run `mise which seikika` to see the CLI path. | Install from the intended checkout with `mise install`. Use `mise exec -- seikika --version` to check the result. |
| The CLI runs but `doctor` cannot find the connector | Run `mise which seikika-connector-runner`, or substitute the binary your manifest names. | Add the connector to your config, run `mise install`, and retry with `mise exec -- seikika doctor .seikika`. [Connector setup](/start/install/#install-a-connector) |

### Portal checks

| Symptom | Check | Recover |
|---|---|---|
| Installer URL returns 404, or `seikika` is missing after installing | Check the release's assets and your shell's `PATH`. The 0.1 release assets use the name `toolbox`. | Choose a release with Seikika assets, such as 0.7.0, or [build from source](/start/install/#build-from-source). |
| A report stops with `cannot start seikika-connector-assessments` | Run `seikika doctor .seikika` and look for `MISSING connector seikika-assessments`. | Since 0.7, every portal needs this connector. Add it to your mise config with the same version as the CLI, then run `mise install`. [Starter mise config](/start/install/#install-for-a-repo-portal) |
| `doctor` reports a missing connector or tool | Run `seikika doctor .seikika` from the repository root. | Install the named connector or the pinned tool version and rerun `doctor`. |
| `validate` reports a missing test file | Compare the manifest's `tests` entries with the files in the portal directory. | Copy the starter's `tests/` and `fixtures/` alongside the manifest. |
| A package cannot load on a clean runner | Check that `seikika.lock` is committed and available in the portal directory. | Run `seikika install --frozen` with Git access before reporting. |
| CI reports a missing or stale baseline | Check the job's portal directory and `results.json` path. | Follow [Gate pull requests](/operators/ci/) to create the baseline or record a reviewed improvement. |
| The result shows a new failure | Read the reported scorecard, evidence, and fix. | Correct the underlying issue and rerun the same command. |

## Running a portal

| Symptom | Check | Recover |
|---|---|---|
| Server reports an address already in use | Check which port you supplied with `--listen` or `PORT`. | Select an unused loopback port for the local tutorial and update the client URL. |
| Server needs `openfga` | Run the OpenFGA binary with `version` and check `SEIKIKA_OPENFGA_BIN`. | Install the server binary and set its absolute path. Keep authorization enabled for permission examples and shared deployments. |
| `/healthz` responds but `/readyz` returns 503 | Read the readiness problem code and server logs. | Check the database connection, initial connector runs, or federation child access. Retry readiness once the first snapshot is available. |
| A read returns 401 | Check the host, authentication mode, and credential. | In the loopback tutorial use `--as`. For a shared portal use a token or the identity provider your operator configured. |
| HTTP 403 `identity-unmapped` | Your provider knows the person, but the catalog does not. Exactly one `User` must match the claim. | Add the person to the source, or remove the duplicate. |
| The server exits with `shared authentication requires a manifest authorization model` | Check whether the manifest has an `authz` section. | [Configure permissions](/operators/access/#configure-permissions). Do not set `SEIKIKA_ALLOW_UNRESTRICTED=1` to get past it, because it makes everyone who signs in an administrator. |
| HTTP 403 `insufficient-scope` | Compare the token's scope with the request. | Issue a token with the scope the request needs. |
| HTTP 404 for an entity that exists | Open `/v1/me` with the same credential. | The person may not see the entity. Check the relationships that `can_view` needs. |
| A field or scorecard rule shows a redaction marker | Check the required relation in the response. Ask the operator to confirm your identity and access. | Handle the hidden value in your client. Request access through the portal's usual process if you need the details. |
| From release 0.21, a connector reports `Permission denied` for a file | Check whether the file is in the state directory, the portal or the user's home directory. | Name a separate directory in the connector's configuration. `SEIKIKA_CONNECTOR_FILES=open` turns the protection off. |
| `/readyz` reports unconfined connectors | Check the host's Landlock support and `SEIKIKA_CONNECTOR_CONFINEMENT`. | Use a supported host and `required` confinement when your deployment depends on that boundary. |

## Actions and static reports

- If a child action is missing or a parent signature is refused, check the [federation setup](/operators/federate-actions/#diagnose-a-federation-problem).
- If a run is waiting or shows `unverified`, check [what each run state means](/users/actions/#request-an-action-on-a-portal).
- If a published report returns 404 or shows stale data, check [static report hosting](/operators/publish/#troubleshoot-a-published-report).

## Get help

Report reproducible problems in [GitHub Issues](https://github.com/seikika/seikika/issues). Include the version or source revision, platform, exact command, and a small sanitized example. Follow the [security policy](https://github.com/seikika/seikika/security/policy) for vulnerabilities.
