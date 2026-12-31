# How users hear of a change

*Status:* Proposal. The length of the notice is open.

Fourteen of 15 reviewed [public contracts](./public-contracts.md) say nothing about how a user learns of a
breaking change, or how long the old way goes on working. This page proposes one rule for all of them, so
that each specification needs a single link. It is for maintainers, and about the box: what a release
tells the people who upgrade.

## Why a number of releases is not enough

Two earlier decisions promise notice "two minor releases ahead", for
[observations](../decisions/D01MA2HE135BKQ76GT8Q2Q7FKBG.md) and
[datasets](../decisions/D01MA5AXGH33H3HV6SXA4EH1J9T.md). Release 0.19.0 came out on 2026-12-26 and 0.21.0
on 2026-12-31. At that pace the whole notice passes within a week, and a team that upgrades every month
never sees it. So the rule needs a length of time as well.

| Project | Its rule |
|---|---|
| Terraform | Configurations for 1.0 work in all of 1.x, which is maintained for at least 18 months |
| Backstage | A deprecation ships in at least one monthly release before the removal |

## Proposed rule

From 1.0, for everything that a public contract promises:

1. **Old and new work side by side first.** The release that brings the new way keeps the old one.
2. **The old way goes only in a major release,** at least **six months** and two minor releases after the
   notice, whichever ends later.
3. **The notice appears in three places:** under "Deprecated" in the release notes, on one page of the
   documentation that lists everything on its way out, and where the user meets the old way.
4. **Each notice names** the replacement, the release that announced it and the earliest removal.

A fix for a security hole can break something at once. Its release note says what breaks and why.
Before 1.0, and for a part that is marked as a preview, a release note in the same release is enough.

### Where the user meets the old way

| Contract | Notice |
|---|---|
| Portal and package files, access models, rule expressions | A warning from `seikika validate` |
| Baselines and assessments | A warning from the command that reads the file |
| Commands and flags | A line on standard error. Standard output stays as it was |
| Settings and chart values | A warning in the server's log at the start, and in the notes that Helm prints |
| GitHub steps | A warning annotation on the run |
| HTTP API and agent tools | A `Deprecation` header, and the tool's description |
| Connector protocol | A warning in the server's log that names the connector |
| Metrics | Its help text in the scrape. An alert rule can't show a warning, so both names are recorded |

### What stays open

- **Fixes for an old major release.** This rule says when a removal may come, not how long 1.x gets
  fixes after 2.0.
- **The two earlier decisions.** Datasets and observations would get the longer notice too. That needs a
  new decision that replaces their "two minor releases".

## How it would be checked

The [comparisons with the last release](./public-contracts.md#compare-with-the-last-release) fail on a
removal today. With this rule, a removal passes only if a list of announced changes has it, with a date
and a release that are old enough. The documentation page is generated from the same list.

## Sources

- Release dates: [Seikika releases](https://github.com/seikika/seikika/releases), read on 2026-12-31
- [Terraform 1.x compatibility promises](https://developer.hashicorp.com/terraform/language/v1-compatibility-promises), from a search summary
- [Backstage versioning policy](https://github.com/backstage/backstage/blob/master/docs/overview/versioning-policy.md)
- [Second independent review of the public contracts](../research-log/2026-12-31-second-independent-review-of-the-public-contracts.md)
