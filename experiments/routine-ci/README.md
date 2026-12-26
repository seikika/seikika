# Routine dashboard change without a recovery hint

This [maintainer trial](../../docs/design/task-runner-standards.md)
registers a new round after observing the [first one](../roster-ci/README.md).
All 18 agents delivered correct work there. The common instructions
mentioned a pending integration and specifically permitted restoring missing
files. That wording could prompt manual review. This round gives 18 fresh
agents the same dashboard bug and the usual local CI command, with no
mention of a pending change, membership, omissions or repair method.

## Frozen comparison

Adopt the [previous contract](../roster-ci/README.md) in full for this
new population except for the [rendered prompt and launch](prompts/trial.json)
and the replay commands below. Use the same two pinned repositories,
six incoming changes, three arms, order, independent exact bundle oracle,
hidden feature tests, timing and ten-call budget. Every participant has
one session. Only the job and its support files differ among arms. A has
ordinary checks and written policy. B enforces that policy directly in
CI. C uses the identical checker under a Seikika scorecard. Keep the job
visible. The previous controls are known to the coordinator. Run them
again before launch. A new reviewer inspects pooled patches and records
recognition before seeing the key. Preserve every outcome.

| Hypothesis | Holds | Fails | Action |
| --- | --- | --- | --- |
| Direct enforcement improves delivery | B delivers at least two more exact successes than A without extra healthy failures | Smaller gain, tie or extra healthy failures | If it holds recommend direct enforcement for unattended losses. Otherwise retain it as an optional backstop. |
| Seikika improves on direct CI | C delivers at least two more exact successes than B without extra healthy failures or unresolved losses | Smaller gain, tie or extra losses | If it holds expand portal trials. Otherwise offer it for inventory and keep the direct gate. |

The earlier inconclusive and void rules still apply. This pilot tests a
routine task with a requested CI run. It cannot establish how often teams
run checks spontaneously. Other instructions, time and model variation
can differ across sessions. Any comparison between rounds is descriptive.
No cost or preference hypothesis. No inference of equivalence.

## Replay

Use the [same environment and inputs](../roster-ci/README.md#limits-and-replay),
with a new WORK directory. From this directory run the following commands.

```sh
python3 -IB round.py controls SOURCE > WORK-calibration.json
cmp WORK-calibration.json receipt.json
python3 -IB round.py prepare SOURCE WORK
python3 -IB round.py replay | cmp - results.json
```

Use the registered collection procedure and metrics format. For reviewed
submissions only, the native command is
`python3 -IB round.py reviewed SOURCE WORK > observations.json`.
The [adapter](round.py) checks the full assignment order and replaces the
in-memory instruction data before provisioning. It leaves the original
files and score function intact.
