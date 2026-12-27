# Backstage documentation in a portal

This portal shows two repositories' existing Backstage files: a TechDocs folder (`mkdocs.yml` and
`docs/`) and OpenAPI definitions that `catalog-info.yaml` points to. Everyone signed in can read
Payments. Only its team can read Ledger, so its pages stay out of other people's search results.

You need the Seikika CLI, `seikika-connector-git-files` and OpenFGA on your `PATH`. From this
checkout's root, serve the example:

```sh
export ACME_REPOS=$PWD/examples/backstage-docs/repos
seikika serve examples/backstage-docs --fixtures
```

Open <http://127.0.0.1:8080/?as=alice#docs>. Alice is on the payments team and sees the Payments
service and the Payments API. Search for `refund` to find both a page and an API operation. Then
open the same address with `as=bob`. Bob is on the ledger team, so the list also has Ledger.
A search for `heliotrope` finds a page for Bob and nothing for Alice.

`fixtures/git-files.ndjson` holds what the connector reads from `repos/`. After you change a file
there, run `scripts/docs-acceptance.sh --write`.

Check the catalog mapping, then the pages, search and permissions in a browser:

```sh
seikika test examples/backstage-docs
scripts/docs-acceptance.sh
```

[Show documentation in your own portal](https://seikika.com/next/operators/documentation/) ·
[Design](../../docs/design/documents.md)
