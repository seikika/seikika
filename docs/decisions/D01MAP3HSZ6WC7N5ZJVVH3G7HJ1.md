---
id: D01MAP3HSZ6WC7N5ZJVVH3G7HJ1
decided: 2026-12-25T08:10:00Z
---

# Answer a permission check from the snapshot's own tuples when they settle it

## Context and Problem Statement

The authorization maintainers amend how a served portal uses OpenFGA
([D38](D01M7V8P2VN0000000000000000.md)). OpenFGA still defines what a model means, still runs
beside the server and still answers every check this decision does not name.

## Decision Outcome

**Decision.** Each published snapshot carries an index of the tuples derived for it. A read fenced
to that snapshot, or any request on a portal without Postgres, takes its answer from the index when
the model builds the relation from direct types, usersets, wildcards, `or`, computed relations and
`from`. OpenFGA answers everything else: a relation that uses `and` or `but not`, a name that is not
a plain `type:id`, more than 20 nested relations, and, on a portal with Postgres, any request that
is not fenced. The evaluator answers as OpenFGA would or declines. It never guesses.

**Why the index is safe to answer from.** Tuples are derived, so they change only when a snapshot is
published. The server serves a read only if that snapshot is still the installed one after the read
has finished. When another instance installed the snapshot first, this one compares the installed
tuples with its own and leaves every check to OpenFGA if they differ, as they can during an upgrade
to a release that derives other tuples.

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| Ask OpenFGA for every check, in parallel batches | A 10,000-entity list needs about 400 checks. They took about a second under load and used every core, and parallel batches would compete for the same ones |
| OpenFGA `ListObjects` | One call returns at most 1,000 objects by default, so a short answer cannot be read as a denial |
| Decide lists from group membership | It restates one model's rule in Rust. A portal's model can say anything |
| Warm the decisions after each publication | It costs every caller's checks on every change, and the first read by a new caller is still slow |

## Consequences

**Operator control.** `SEIKIKA_AUTHZ_CHECKS` is `snapshot` by default. `verify` serves OpenFGA's answer
and logs an error where the index would have differed. `openfga` turns the index off. Another
`Authorizer` keeps every check unless it opts in, because its rules may not be OpenFGA's.

## Confirmation

**Evidence.** [Random models and tuples](../../crates/seikika-authz/tests/graph.rs) compare the index
with OpenFGA 1.22.1, including tuples its write API would refuse. [Server tests](../../crates/seikika-api/tests/snapshot_checks.rs)
compare whole responses after each permission and catalog change, and read from two instances while
a membership comes and goes. The [measurements](../research-log/2026-12-25-uncached-reads-without-openfga-calls.md)
record what this gained and what it left.

**Reopen** when a check answered here differs from OpenFGA's, when the model language gains
conditions or contextual tuples, or when the pinned OpenFGA version changes and those tests fail.
