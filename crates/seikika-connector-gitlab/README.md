# seikika-connector-gitlab

[Collect GitLab groups and projects](https://seikika.com/connectors/gitlab/).

Reads projects and group membership from GitLab.com or a self-managed GitLab instance.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Use the connector

Configure a group and a token with `read_api`. Declare both `group` and `project` record
kinds. Group membership records cover direct members who meet the configured access level.
A subgroup's `parent` is its immediate parent's full path. Each project supplies
its numeric `id` and owning `namespace`. The [monorepo fixture](../../examples/nested-monorepo/README.md)
maps these fields to catalog edges across multiple subgroup levels.

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Build and check the GitLab example](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/docs/design/forges.md#6-testing-against-a-real-gitlab)
- [Connector source and tests](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/crates/seikika-connector-gitlab/src)

Enable `ciLint: true` to add a commit, GitLab CI Lint verdict and diagnostics to each
active, group-owned project. An unavailable audit yields a null verdict. Run the
[fleet audit example](../../examples/gitlab-fleet-ci/README.md) to score those facts.
