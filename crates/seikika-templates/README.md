# seikika-templates

[Collect GitLab groups and projects](https://seikika.com/connectors/gitlab/).

Carries out a Backstage software template as an action with a preview. `seikika-scaffold` runs the steps in
memory. This crate reads the files that the steps fetch and makes the changes that they publish: on the source
host of the connector that uses it, and in GitLab, Gitea, Argo CD and Kubernetes.

A preview lists every change and makes none. A run goes through the template again, compares the changes with
the confirmed ones, and only then makes them. It stops at a change that differs. A change whose answer was
lost is listed as one that may have been made.

This Rust crate is a tool that the GitHub and GitLab connectors use. Operators start with the
[guide to Backstage templates](https://seikika.com/next/operators/backstage-templates/).

## Where to start

- `Host` for what a connector supplies: how to read a repository, and how to carry out a step there.
- `Runner` for a preview and a run.
- `Places` for the settings that give access to the other services.

```sh
cargo test -p seikika-templates
```

The tests against a real GitLab, Gitea, Argo CD and Kubernetes API server are in `scripts/gitlab` and
`scripts/template-places`.

- [Why it works this way](https://github.com/seikika/seikika/blob/main/docs/decisions/D01MATXQKD684S66DM0E1H571AW.md)
