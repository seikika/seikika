---
id: D01M8W1HS7H5R80QYAAWY2MXASE
decided: 2026-12-02T19:20:00Z
---

# One kind, many owners; words declared where catalogs meet

## Decision Outcome

A kind has one owner, recorded as `kinds[].owner`. Other teams add fields to it with
`kindExtensions`, each under a namespace it owns. The fields fold into the kind as
`<namespace>.<field>`, CEL reads them as `entity.<namespace>.<field>`, and every entity of the kind
carries each namespace as an object, empty without data. An extension's map rules decorate
entities and never create them. Two extensions share a namespace only when they have the same
owner. A namespace can't shadow a base field, and `extensible: false` closes a kind. `validate`
reports each conflict and names both owners. Two kinds with one name in one portal remain an
error, and the message now names both owners and both ways out.

Across portals, a word's meaning is declared by the parent where the catalogs meet, in
`federation.terms`: `shared` merges the uses into one kind in that view, and `distinct` keeps
them apart, labelled by source, with aliases for a source that calls the concept something else.
One owner, or one identical definition, in many portals is inherited and merges without a
declaration. Anything else that two owners use is a collision, kept apart and reported as a
warning, or as an error with `strictTerms`. A decision made lower in the tree travels up, and an
ancestor's own declaration overrides it. A merged word must merge safely: one type per base
field, one owner per namespace, and one type per published field across the versions in use.
`validate --tree` reports these findings and fails on errors.

## Pros and Cons of the Options

The alternatives were global kind names (two teams can't use one word for two things), automatic
merging by name (a UI kit's buttons become deployables) and owner-qualified kind names everywhere
(every scorecard and query names a team). Namespaced fields follow Apollo Federation's rule that
one subgraph owns a field. Declared terms follow Backstage's namespaced entity references and the
domain-driven design practice of mapping bounded contexts at their boundary. Breaking-change
detection follows schema registries' compatibility checks.

## Consequences

Organization scenarios in `examples/enterprise-federation/orgs/` test this model, run by the
`seikika-org` crate, replayed through the CLI, and compiled to WebAssembly for the site's
federation playground.

## More Information

See [enterprise federation](../design/enterprise-federation.md).
