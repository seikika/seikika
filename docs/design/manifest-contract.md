# What the manifest promises

*Status:* Proposal. The check against the last release is built. The decisions below are open.

`seikika.yaml` lives in repositories we can't edit. This page proposes what a release may change about
it, for operators and package authors. It is about the box: the file that carries a team's standards.

## Where it stands

| Question | Finding |
|---|---|
| Has the schema broken before? | From 0.7.0 to this checkout, no field was removed, retyped or made required. Conditions between fields changed in three places and need a reader's judgment |
| Do published portals still validate? | All 14 example portals of 0.20.0 that stand alone do |
| Would we notice a break? | Now yes: [`released_manifest.rs`](../../crates/seikika-model/tests/released_manifest.rs) compares the schema and those portals with the last release |
| Did older reserved names cost users? | `Language` became a reserved kind, so the 0.7.0 and 0.9.0 `languages` packages no longer validate |
| How large is the promise? | 30 top-level sections. No portal in this repository uses `history`, `notifications` or `display`, and one or none outside our own uses `waivers`, `traits`, `collections` or `ui` |

## Proposed rules

1. **Reading:** 1.x accepts every manifest that 1.0 accepted, with the same meaning. `apiVersion`
   `seikika.com/v1alpha1` and `seikika.com/v1` both work and mean the same.
2. **Adding:** a release may add optional fields. A manifest that uses one fails on an older release
   with the field's name, because unknown keys stay errors.
3. **Preview sections:** a section marked `preview` in the schema may change in any minor release, with
   a release note. `seikika validate` says when a manifest uses one. It leaves preview once portals
   other than ours have used it.
4. **Output:** diagnostic codes, paths and exit status are stable. Message text is not.

Terraform draws the same lines for its 1.x releases: experiments may change and warn when used, new
features don't work in older versions, and prose output is not an interface.

### Which sections would stay in preview

| Stable at 1.0 | Preview at 1.0 |
|---|---|
| `apiVersion`, `portal`, `policies`, `connectors`, `kinds`, `kindExtensions`, `kindGroups`, `scorecards`, `tracks`, `campaigns`, `waivers`, `rubrics`, `panels`, `tools`, `authz`, `actions`, `tests`, `include` | `surfaces`, `history`, `notifications`, `traits`, `display`, `collections`, `forges`, `ci`, `languages`, `ui`, `mcp`, `federation` |

## Faults to fix before 1.0

**A repeated key wins silently.** With `scorecards` written twice in one file, the second list replaces
the first and `seikika validate` reports no error. An empty second list turns every gate off. The YAML
specification requires keys to be unique. Proposal: refuse the file and name both lines. Only files
that already lose content are affected.

**`portal.seikika` does nothing.** It is required and described as the pinned version, and 9.99
validates on 0.20. Docker Compose had such a field: it stayed in files for years after the program
stopped reading it, and removing it from output broke another tool. Proposal: read it as the oldest
release the manifest works with, and refuse to load on an older one, like Terraform's
`required_version`. Existing values keep working, except where the number is newer than the program.

**A byte order mark is refused** with a message about several documents. Proposal: accept it.

## Sources

- [Terraform 1.x compatibility promises](https://github.com/hashicorp/terraform/blob/v1.5.7/website/docs/language/v1-compatibility-promises.mdx), read in the 1.5.7 source
- [Compose: version and name](https://docs.docker.com/reference/compose-file/version-and-name/) and [the `docker stack deploy` failure](https://github.com/docker/compose/issues/9907), from search summaries, not read in full
- [YAML 1.2.2, mapping keys](https://yaml.org/spec/1.2.2/#nodes), from memory, not reread
- [Public contracts](./public-contracts.md)
