# Repository catalog

[Build a catalog of repositories](https://seikika.com/packages/repository-catalog/).

Map one GitLab or GitHub connector's inventory to `Repository` entities. Build the CLI and selected connector from the same checkout. Vendor this package or pin it with the normal package workflow. [Package guide](../../npm/site/src/content/docs/packages/repository-catalog.md)

For GitLab, use a token with `read_api`. This inventory includes active projects visible within the group scope, including subgroups and shared projects.

```yaml
include:
  - package: packages/repository-catalog
    with: {connector: forge, instance: gitlab.com}
connectors:
  - name: forge
    package: builtin:gitlab
    runtime: in-image
    config: {group: acme, token: '${env:GITLAB_TOKEN}', kinds: [project]}
    records: [project]
    freshness: {project: 1h}
```

For GitHub, select `repository-inventory` explicitly. The connector reads the organization's repository listing with metadata read access and resyncs the full list. The list may include archived repositories.

```yaml
include:
  - package: packages/repository-catalog
    with: {connector: forge, instance: github.com, record: repository-inventory}
connectors:
  - name: forge
    package: builtin:github
    runtime: in-image
    config: {org: acme, token: '${env:GITHUB_TOKEN}', inventory: [repository-inventory]}
    records: [repository-inventory]
    freshness: {repository-inventory: 1h}
```

Choose an `instance` identifier for the forge installation and keep it stable across endpoint and connector changes. Use a hostname or a lowercase slug. Repository IDs include the forge, instance, and numeric provider ID. The repository path and page URL can change independently. To adopt the package in a portal with a `Repository` kind already defined, migrate the declaration, references and baselines together.

Run `seikika test packages/repository-catalog/tests` for the GitLab fixture. Run `seikika test packages/repository-catalog/tests/github` for the GitHub fixture.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `connector` and repository identities.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/repository-catalog/tests` and inspect the 2 fixture checks.
This check covers project records from the configured connector. Verify other provider versions separately.
Private projects outside the credential scope may be absent. Compare the observed list with an independent roster.
