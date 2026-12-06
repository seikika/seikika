---
date: 2026-12-05
---

# Connector adapters and portal coverage

Research for [design/connector-adapters.md](../design/connector-adapters.md), a proposal. Two agents
read primary sources from shallow clones; nothing from the clones was run.

| Question | How it was answered | Result |
|---|---|---|
| What the Singer and Airbyte protocols carry | airbyte-protocol @ `79375c2`, airbyte-python-cdk @ `2d5d0d6`, singer-io/getting-started @ `f795829`, singer-python @ `f9c3c18`, meltano/sdk @ `9928aef` | Neither has fetch-by-id, a delete message or relations; Airbyte `GLOBAL` state carries required `stream_states[]` |
| How large the catalogs are, and their licenses | All 615 `source-*/metadata.yaml` in airbytehq/airbyte @ `128c721`; meltano/hub `_data/` @ `6f59eda` | 606 Airbyte sources ELv2, 9 MIT; 513 active manifest-only; 655 Singer extractors, 244 variants of which wrap Airbyte images |
| Which systems portals cover | port-labs/ocean @ `a7cf416`, backstage @ `19f610e`, community-plugins @ `d64a622`, Roadie @ `631b346`, Cortex and OpsLevel Terraform providers and Go client | Kubernetes, Argo CD and SonarQube are covered by 3–4 of 4 portals and have no Airbyte source; no portal lists Postgres as a catalog source |
| Independent fact-check of the draft | A third agent checked the draft against the same clones and this repository | 11 errors and 9 nits, all fixed before the second commit. The design changes: SDK taps catch SIGTERM, write state and exit 0 (`tap_base.py`, `plugin_base.py`), so a signalled run is `cancelled` whatever its exit code; a `GLOBAL` source is read with every stream selected; Singer state is merged per stream; no cursor moves past a quarantined record; target mode writes state only after success; `replication-method` is not discoverable (`DISCOVERY_MODE.md`) |

**Not verified hands-on:** installing `airbyte-cdk` 7.49.0 from PyPI into a scratch virtualenv
worked, but running its `source-declarative-manifest` was refused by this session's permission
policy, so no source or tap output was captured. That is the plan's phase P0. Docs hosts were not
read; GitHub release downloads failed, so `mise` and the pinned report tools could not be
installed, and `.seikika/results.json` was not regenerated in this session.
