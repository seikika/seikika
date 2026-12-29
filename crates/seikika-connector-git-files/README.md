# seikika-connector-git-files

[Read catalog entries from a checkout](https://seikika.com/connectors/git-files/).

Reads catalog files from local checkouts, GitHub, GitLab, Azure DevOps or Bitbucket.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Use the connector

Configure the organization and file paths. For local reads, also set the checkout root.
With `splitKinds` enabled, one multi-document Backstage file can produce several catalog
records.

With `backstage` in place of `splitKinds`, it sends the records the
[Backstage connector](../seikika-connector-backstage/README.md) sends, groups and users
included, with no Backstage running. Groups and users count only from the repositories
`orgFrom` names. A file with an error keeps the entities it declared before, and
the failed read names it.
[Build a portal from catalog files](https://seikika.com/next/operators/catalog-files/)

`host` chooses the code host: `github` by default, or `gitlab`, `azure-devops`, `bitbucket-cloud` or
`bitbucket-data-center`. Each read asks for the newest commits, then for the files of repositories that
have a new one. A token that can only read is enough.
[Read catalog files from GitLab, Azure DevOps or Bitbucket](https://seikika.com/next/operators/code-hosts/)

With `documents` also enabled, it reads the TechDocs folder and the API definition that a
catalog file points to, and the decision records in the folder that `backstage.io/adr-location`
names. `readmes` adds each component's README. [Show documentation in a portal](https://seikika.com/operators/documentation/)

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [See the local file connector example](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/examples/acme-live/seikika.yaml)
- [Connector source and tests](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/crates/seikika-connector-git-files/src)
