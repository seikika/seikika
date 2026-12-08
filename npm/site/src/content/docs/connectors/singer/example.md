---
title: Worked example — Score a service inventory kept in a spreadsheet
description: "A platform engineer reads a team's service CSV through a Singer tap and finds the services nobody can page."
sidebar:
  label: Worked example
  order: 3
---

A team keeps its services in a CSV file: a name, an owner, a tier, an on-call rotation and a runbook link. Before the platform team moves the list into the catalog, a platform engineer wants to know which services nobody could page tonight. Can they read the file as it is, without writing a connector?

## What the operator connects

The operator runs a Singer CSV tap, such as MeltanoLabs `tap-csv`, through the Singer adapter, and maps the tap's `services` stream to the `service` kind. The example portal maps each record to a Service entity and scores it on the Operable scorecard: an owner for bronze, and a rotation and a runbook for silver. [Configuration reference](/connectors/singer/reference/) · [Example manifest](https://github.com/seikika/seikika/blob/main/examples/singer/seikika.yaml)

## Read the result

From the Seikika source checkout, replay the fixture. It holds the three records the adapter sent when MeltanoLabs `tap-csv` 1.2.0 read the example's `services.csv`. It needs no tap.

```sh
seikika report examples/singer --fixtures -o html --out singer-report.html
```

Open the report, choose **service:mailer**, and open **Operable**. Mailer fails all three rules, because the file gives it no owner, rotation or runbook. Fill in its owner column first to reach bronze. **checkout** and **search** are already silver.

![The Mailer service's Operable scorecard in the Seikika fixture report: Has owner, Has oncall and Has runbook all fail](/connectors/screens/singer.png)

## Read the tap live

The acceptance script runs the conformance kit on the adapter, reads the tap live with `seikika report`, and checks that the scores equal the fixture's. Build the workspace first with `cargo build`.

```sh
scripts/singer-acceptance.sh
```

Success ends with `ok: ["service:checkout=silver","service:mailer=none","service:search=silver"]`. Without `SINGER_TAP` the script uses `examples/singer/tap/replay-tap.sh`, a stand-in that replays what `tap-csv` 1.2.0 printed for the file. To read the file through the tap itself, install it and set `SINGER_TAP` to its executable; `SERVICES_CSV` picks another file.

```sh
tap_csv=git+https://github.com/MeltanoLabs/tap-csv@c38030a4a91f5132653a1891548b9a1df0702e99
python3 -m venv .venv
.venv/bin/pip install "$tap_csv"
SINGER_TAP=$PWD/.venv/bin/tap-csv scripts/singer-acceptance.sh
```

If the tap sends a record without its `id` key, the read ends `partial` and the record is reported as an `invalid_message` error, not dropped. If the tap fails part way, no service is removed, because the adapter closes a snapshot only after a clean exit.

[Acceptance script](https://github.com/seikika/seikika/blob/main/scripts/singer-acceptance.sh) · [Connector overview](/connectors/singer/)
