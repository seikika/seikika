# Release retrospectives

[Review evidence from a release](https://seikika.com/packages/release-retrospective/).

This standards package covers one maintainer practice. Every authorized release gets a retrospective using delivery evidence and the operator's judgment. A failed publication gets the same review as a successful one. A candid account of a difficult release can pass all three criteria.

The package uses Seikika's existing runner, expected inventory and lifecycle rubric. A team's release system owns enrollment. A person or agent who observed the release owns the judgment. The package changes no publication settings.

## Apply the standard

Include this directory as a package in your portal. Set `with.evidenceCommand` to a command that emits one attempt per line in the format in [the fixture](tests/fixtures/release-attempts.ndjson). Use a stable entity ID across retries. The record's `hash` is the first 12 lowercase hexadecimal digits of a content digest. Keep observed timings and outcomes in `delivery` so a change to that evidence reopens the relevant judgments.

Supply a portal-relative `expectedInventory` file containing `{"subjects":["release:demo/12"]}`. Construct it from the system that authorizes releases, independently of review files. The ordinary report checks this roster. The audit lifecycle plan names each unresolved criterion for each observed release. Use both checks so a lost observation cannot hide an obligation.

The review brief asks what required intervention, what the team should repeat or change, and whether the previous improvement helped. Explain your answers and cite the PR or run. A first release can explain why it has no previous action to evaluate. A passing verdict records that the question has been answered. The operator's account carries their judgment about release quality.

## Seikika's own releases

This package remains a supported portal example. The maintainers now use
[release learning](../../verification/standards/release-learning.yaml) directly.
See [the operator procedure](../../docs/RELEASING.md#review-each-release).
Four historical rubric files remain as original evidence. New releases need
one account in the reviews directory. The audit has no dependency on a
particular portal or a previously published Seikika binary.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `expectedInventory` and release attempts reconciled to a roster.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/release-retrospective/tests` and inspect the fixture result.
This check covers release attempt and roster records. Verify other provider versions separately.
A missing delivery lane cannot establish completion. Compare the archive and roster before scoring.
