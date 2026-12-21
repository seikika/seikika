# seikika-connector-runner

[Turn command output into records](https://seikika.com/connectors/runner/).

Runs configured local tools and feeds their results into Seikika. It can collect test
output, lint findings, or records printed as newline-delimited JSON.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Package jobs

A package can run a tool with `parse: ndjson` and declare its record kinds.
For a structured argument, use `jsonArg`. The runner appends the JSON as one argument.
Run `seikika-facts files --json '{"docs":["*.md"]}'` from a checkout to reproduce
Markdown records directly. Older manifests use a [compatibility adapter](../../docs/reference/workspace-connector.md).

## Use the connector

Run it with commands and a checkout you trust. Jobs execute with the connector process’s
permissions. Use each finding’s recorded command to reproduce it with the original tool.

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [See local runner jobs](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/portal/seikika.yaml)
- [Connector source and tests](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/crates/seikika-connector-runner/src)
