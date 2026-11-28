# Meets campaign batch 10

Maintainer SDLC. The [20 subjects](cohort.txt) cover the remaining independently reviewable comparison rules. The batch started with zero of those subjects passing and 199 of 375 overall.

## Assessment and repair

Install-size guidance now targets files the footprint probe actually counts. Federation guidance points to a current inventory example and calls for equivalent evidence in both comparison arms. The archived product records still describe the original releases. The first ratchet and all 173 portal tests passed. Meets reached **217 of 375**, with **18 of 20** passing.

Two items remain open. Recovery evidence needs an updated assessment of corpus coverage, and the credential-isolation review needs a pinned defensive verification of the claimed boundary.

## Retrospective

The pre-read equivalence gate checked every expected owner-component pair. The recovery timer waited for readiness and one terminal component, then published a result without checking ownership again. An isolated fixture with the terminal component available and one owner-component pair missing after restart still published a result. Apply the existing equivalence check after the timed recovery signal as a publication gate. Verify both complete and incomplete fixture paths.

## Framework change and replay

The benchmark now compares the restored owner-component digest with the verified pre-restart digest before it publishes. Readiness and the terminal read still end the timer, and the deeper equivalence check decides whether the measured result can be published. The complete fixture wrote a result. The missing relationship fixture failed with a diagnostic and wrote no result. Python compilation, Ruff and portal validation passed.

The assessment replay was byte-identical and the manifest matched its digest and passing IDs. All 199 earlier passes held, and the final ratchet reported no regressions. The [cohort outcomes](outcomes.csv) retain the repair and evidence request as open. The live assessment runs skipped the runner and GitHub Actions connectors.
