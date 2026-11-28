# Guide adopters and stewards through a disputed standard

## Summary

The agent guide starts with the outcome a standard is meant to protect. It explains how to test that outcome, record a rollout delay, file a concern or reject a specific revision as the team's delegate. The author guide follows the evidence back to the source and asks the steward to test both a healthy example and a broken control before publishing a successor. The operator guide shows how to update the pin and assignment and record the adopter's verification on the original case. The philosophy page links these role-specific guides to the observed hearing and its limits.

This is maintainer work on public docs for the user, package author and operator development lifecycles. It starts at a single repository and follows its published decision back to the originating case. The four existing routes and the operator's charter and filing procedure are preserved.

## Verification

- Used the supplied local Seikika 0.2.1 binary with the checkout at `baed906`. Rehearsed the sample charter in temporary storage using the local principal. Exercised identity, assignments, list, file, reject, show, acknowledge, correct and verify. Switched the binding to 2.0.0 before verification. The v1 case ended with `everRejected: true`, `review: corrected`, `stance: verified` and `gate: enforcing`. This single-account check covers the examples' syntax and state transitions. Independent reviewer authentication requires separate identities.
- Used the workbench's disposable itoa checkout. The original rule failed with the manifest present. The corrected rule and Cargo's explicit root-manifest lookup both passed with the manifest present, both failed when it was moved aside, and both passed after restoration.
- Validated the package example with `seikika validate packages/github-actions/tests` and ran `seikika test packages/github-actions/tests`. All 11 expectations passed.
- Checked all 33 internal links across the changed pages, including their heading anchors, and ran `git diff --check`.
- Ran a targeted repository report with unrelated network, tool and SDK connectors skipped. All four pages reached gold on the maintainer-site scorecard and passed each of its six rules.

## Remaining checks

The Astro build could not install its dependencies. The registry was unreachable and the offline store lacked package metadata. The default repository ratchet stopped in the SDK-docs connector. The full hearing smoke harness expects a workspace outside the source checkout. Running its copy within this assigned directory encountered Cargo's enclosing workspace during its metadata check. The two focused CLI and crate checks above exercised the documented behavior separately.
