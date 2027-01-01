---
title: Worked example — Find radar advice that says no reason
description: "A platform team reads its tech radar from one JSON file and finds the entry that tells people to stop without saying why."
sidebar:
  label: Worked example
  order: 3
---

Your team’s tech radar tells developers to stop using a tool. The first question you’ll hear is “Why?” Find the entries in the radar’s JSON file that leave that question unanswered.

## What the operator connects

The operator includes the `tech-radar` package and gives it the file’s address. The package is a set of settings for the HTTP connector: which address to read, where the entries are, and which fields to keep. The connector reads the whole file and stores each entry, so each one becomes a catalog entity that a scorecard can check. The operator’s own part is that scorecard. [Configuration reference](/connectors/http/reference/) · [Example manifest](https://github.com/seikika/seikika/blob/main/examples/tool-panels/seikika.yaml)

## Read the result

From the Seikika source checkout, replay the fixture. It holds what the connector read from [the example’s radar](https://github.com/seikika/seikika/blob/main/examples/tool-panels/radar.json), so it needs no server.

```sh
seikika report examples/tool-panels --fixtures -o html --out http-report.html
```

Open the report, choose **Force pushes to a shared branch** under Technology, and open **Radar advice**. **Says why** fails, because the entry is on Hold without a reason. MongoDB is on Hold too and passes, because its newest step says what to use instead.

![The Radar advice scorecard of an entry on Hold in the Seikika fixture report: Says why fails, because the entry has no reason](/connectors/screens/http.png)

The team adds a sentence to the entry’s newest step. The next read of the file clears the finding.

## Ask a tool about one component

The same connector can ask a tool a question when someone opens a page, and store nothing. The example’s `payments` component shows ten tools in this way. The acceptance script serves the example over a stand-in of each tool and checks every panel. Build the workspace first with `cargo build`.

```sh
scripts/tool-panels-acceptance.sh
```

It ends with `Tool panels acceptance: all checks passed`. [Connect your own tools](/operators/tool-panels/) · [Connector overview](/connectors/http/)
