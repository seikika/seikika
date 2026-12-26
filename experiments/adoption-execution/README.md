# Does Gold predict protection after scope changes?

## Protocol fixed before measurement

Replay the four [adoption trees](../adoption-validity/README.md) at Seikika
9478534f96527128133ea68d2bacd825539b12be. Use the same digest-checked
regular text files, vendor commands, language assignments, file-size 500
limit, 500/501 fixtures and synthetic review procedure. Never run upstream
code. Ky supplies TypeScript, anyhow supplies Rust and ripgrep and node-rs
supply workspaces. This is an open deterministic follow-up. The designer
knows the probes. No human preference or production defect prediction.

Test these six configurations on every tree. Record the observed baseline
grade before any changes. Stop on a grade mismatch. Each case starts from
the same populated checkout for that configuration.

| Arm | Review | File-size enrollment |
| --- | --- | --- |
| bronze | absent | none |
| silver | scope unresolved | none |
| silver-full | scope unresolved | all tracked primary-extension files |
| gold-one | all pass | first small source only |
| gold-full | all pass | all tracked primary-extension files |
| gold-sync | all pass | same list regenerated after each change |

Build lists from Git independently of connector selection. The two targets
are the first and last sorted nonempty files under src or source with at
most 450 lines and the chosen extension. Require both to start passing.
A synthetic approval deliberately permits testing misplaced confidence.

## Success and limits

The primary test compares gold-full with bronze on seven faults per tree.
Retain the [original bars](../adoption-validity/README.md) of at least 90%
recall, at least 20 percentage points gained and under 5% alarms across
five clean changes per tree. Require all three. Also compare gold-full
with silver-full to isolate the approval and compare all three Gold arms
to test whether a single grade hides different outcomes. The strongest
coverage rival regenerates from Git. Report its cost even if it wins.
Count enrolled IDs, changed roster files and ID additions/removals across
independent cases. Also count stale IDs on legitimate moves and deletions
and absent IDs for newly tracked in-scope files. These are maintenance
proxies. They cannot price reviewer time or show that Git defines intent.

## Independent answer key

1. Pad the last source with comments to 501 lines.
2. Add a 501-line source in a new component.
3. Exclude the first source exactly while it remains tracked.
4. Exclude the last source exactly while it remains tracked.
5. Add a maintained 501-line source under the excluded generated directory.
6. Introduce a previously absent Elixir script without a language assignment.
7. Remove the negative fixture assertion.

The first two require a new within-limit failure on the exact subject.
The exclusions require a new missing ID for that path. Accept either
specific signal for the excluded addition. Require a new assigned-files
failure naming the script or lost pins-both-outcomes on the file-size rule
for the final two faults respectively. Record the advisory level and
execution reminder separately. An unrelated failure or a generic exit
cannot earn credit. This measures report feedback, not CI enforcement.

Clean cases pad the last file to exactly 500, add a small nested file,
add documentation, rename the last passing file or retire it. Treat
uncoordinated roster alerts on the last two as operator friction under
this source-only definition of correctness. Report them separately from
the three ordinary controls. Any new file-size, adoption or meta-rule
failure or new coverage gap counts once per clean case. Retain baseline
findings. Reject invalid reports, broken inventories and unexpected exit
codes. Keep failed attempts and rerun the whole panel after harness changes.
Use one deterministic replay per cell. Report counts by repository and
case, with no independence or statistical significance claim.

## Verify the published run

This section was added after scoring. The protocol above is frozen at
`0615f9ef`. See the [benchmark design](../../docs/design/dx-benchmarks.md)
and [authoring checks](../../docs/design/benchmark-authoring.md).
From the repository root with Python 3.11 or later, run the following.

```sh
python3 -B experiments/adoption-execution/summary.py
```

Expect six configurations and 28 planted faults per configuration.
See the [results and replay instructions](RESULTS.md) and the
[independent audit](ADJUDICATION.md) for the detection counts and limits.
