# Public contracts: what we can't take back

*Status:* Implemented in the maintainer portal. Most surfaces still have gaps, which the portal lists.

A public contract is any surface that people outside this repository write, store or build against.
Seikika keeps a list of them in its own portal, with the evidence that each one can stay stable. Open
the `Contracts with users` group there to see what is settled and what is not.

This page is for the maintainer SDLC. In the terms of [Seikika and tools](./seikika-and-tools.md), it is
about the box: which facts it remembers and reports. Cargo, the fuzzers and the acceptance scripts run
the tests themselves.

## Why a list

An entity ID, an expression and a manifest all end up in files we can't edit. Changing them later costs
every user a migration. Hyrum's Law adds that with enough users, someone depends on every behavior they
can see, whatever the documentation promises. So the list covers two things: the surfaces, and what
people can see on them.

The connector protocol is the model. It got prior-art research, a specification, a decision on how it
may change, messages kept from an old release, a second reader of the specification and a conformance
kit. The scorecard asks the same of every other surface.

## How hard is it to change?

| Door | Meaning | Example |
|---|---|---|
| `one-way` | Every user pays to change it | Entity IDs |
| `costly` | A migration can carry users across | HTTP API |
| `two-way` | We can change it alone | Database tables |

## Where a maintainer looks

| Question | Where |
|---|---|
| Which surfaces exist, and how settled is each? | Scorecard `public-contract` |
| What can users see that nobody has decided on? | Scorecard `observable-behavior`, level `none` |
| Has someone judged whether the promise is clear? | Scorecard `review-public-contract` |
| What do we know is missing? | `gaps` on the surface's page |

`public-contract` is deterministic. It checks that files exist, that the specification names the
surface, that CI runs the tests, and that decisions, old-release checks and independent checks are
declared. It can't tell whether a test is a good one. The rubric `public-contract-quality` asks a
reviewer that, and a surface without a current review gets no level on `review-public-contract`.

## Record a surface

1. Add or edit its entry in [`surfaces.yaml`](../../.seikika/contracts/surfaces.yaml). List only files
   that exist. An empty list is a gap that the scorecard shows.
2. Use the surface as a user would. Add each order, default, limit, error, identifier and missing-value
   behavior to [`behaviors.yaml`](../../.seikika/contracts/behaviors.yaml).
3. Give each behavior a `stance`:

   | Stance | Use it when |
   |---|---|
   | `promised` | It stays. Name the decision in `reason`. |
   | `hidden` | Users can no longer see it. |
   | `unstable` | It visibly varies, or is marked so where users meet it. |
   | `undecided` | Nobody has chosen. Put what you suggest in `proposal`. |

4. Name the test that fails when the behavior changes in `name`, and its file in `check`.
5. Run `seikika assess brief public-contract:ID --portal .seikika`, have someone who did not write the
   surface judge it, and save the assessment.

A decision on how a surface may change goes in `docs/decisions/`. A stance that would break existing
files or clients needs a maintainer's decision first, so leave it `undecided` until then.

## What the checks can't see

- A surface that nobody listed. Look for new ones in each release review.
- A listed test that names a behavior and doesn't test it. The review covers this.
- `notInCi` finds a Cargo test through the workspace's test command. It doesn't show that the test ran
  on a given machine: tests that need OpenFGA skip themselves without it.

## Why a separate file

The facts that can be derived are derived: whether files exist, whether CI runs them, whether the
specification uses the name. What stays in the file is judgment that no single artifact owns, such as
how hard a surface is to change and which test guards which behavior. Each entry points at files, and a
missing or renamed one fails `change-decided` or `change-is-caught`.

## Sources

- [Hyrum's Law](https://www.hyrumslaw.com/)
- [Connector protocol review](../research-log/2026-12-07-seikika-connector-protocol-review.md)
- [How protocol designers build and verify a standard](../research-log/2026-12-07-how-protocol-designers-build-and-verify-a-standard.md)
- [Functional correctness contracts](./correctness-testing.md), the pattern this follows
