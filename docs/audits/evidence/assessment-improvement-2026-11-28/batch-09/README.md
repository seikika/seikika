# Meets campaign batch 09

Maintainer SDLC. The [20 subjects](cohort.txt) cover two comparative scorecards and eighteen comparison rules. They started at zero passing with 180 of 375 passing overall.

## Assessment and repair

The templates guidance now points at an executable change action and a catalog check. The MCP guidance names its code and a read probe, and the notifications rule links to the delivery design. The archived comparison facts and thresholds remain tied to their original run. The review of the security comparison still needs a pinned current-release replay to substantiate its conclusions.

The 173 portal tests and the first ratchet passed. Meets reached **199 of 375**, with **19 of 20** passing in this cohort.

## Retrospective

Many reviews distinguished observed measurements from hand-entered capability facts. Replaying the archived round in a temporary output directory showed that adding a manual field named `mcpToolsListBytes` replaced the measured value. The script wrote the altered comparison without a diagnostic. Detect duplicate field names before publishing either product record. Rebuild the archived round and verify that the protected behavior leaves its measured values intact.

## Framework change and replay

The snapshot builder checks that manual fields and already collected fields have distinct names before writing either product file. The temporary replay reproduced every published data field apart from harness and build identifiers supplied by the replay environment. Injecting the collision on the second product returned an error and published neither product file. Python compilation, Ruff and portal validation passed.

The final assessment replay reproduced the original 13,128-byte queue exactly. The manifest matched the output digest and the nineteen passing IDs. All 180 prior verified passes held, and the final ratchet found no regressions. The [cohort outcomes](outcomes.csv) show the one remaining evidence request. The live campaign runs skipped the runner and GitHub Actions connectors.
