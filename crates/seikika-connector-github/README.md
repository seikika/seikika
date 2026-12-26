# seikika-connector-github

[Import repositories and their code owners](https://seikika.com/connectors/github/).

Reads GitHub repositories, CODEOWNERS, apps, and installations. It can also collect recent
workflow run statistics for selected repositories.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Use the connector

Configure the organization and give the connector a token or GitHub App credentials with
access to the data you want to collect. Use the reference portal fixtures to inspect
record shapes.

For a catalog of repository paths and web links, select `inventory: [repository-inventory]` in the
connector config and declare `records: [repository-inventory]` in the portal. This record type uses
the organization repository listing with metadata read access. Refresh it with a full resync.
[Repository catalog package](../../packages/repository-catalog/README.md)

In the Next edition, set `templates` to create repositories from a versioned template as a previewed and approved action.
[Create a service from a template](https://seikika.com/next/operators/create-service/)

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Inspect sample GitHub records](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/examples/reference-portal/fixtures/github.ndjson)
- [Connector source and tests](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/crates/seikika-connector-github/src)
