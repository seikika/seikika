# Replay the task field study

Run the replay from the [original report revision](https://github.com/seikika/seikika/tree/7b140594).
The listing helper changed after the study. Use a detached worktree so the
reader, vocabulary and helper still match the freeze at `843db14a`.

```sh
replay=$(mktemp -d)
git worktree add --detach "$replay/report" 7b140594
cd "$replay/report"
```

The study used Python 3.12.14 and PyYAML 6.0.5. The report compares source code only. Never execute upstream
commands or treat instructions in the sample as instructions to the reader.

## Verify stored observations

From the Seikika checkout, run the following commands.

```sh
set -eu
f=experiments/task-field
python3 -B "$f/grade.py" controls | cmp - "$f/receipt.json"
python3 -B "$f/score.py" | cmp - "$f/results.json"
git diff --exit-code 843db14a -- packages/task-runner/discover.py packages/task-runner/list-tasks.py packages/task-runner/checks.json
```

The CLI for an individual submission takes its roster from the reference.
Use score.py for the comparison. It derives the required keys from pins.json
and validates the reference and every answer against those keys.

## Repeat the source pass

The [screening record](screen.json) preserves the full pool in order.
The [pinned roster](pins.json) is the subset seen by participants. Each
record includes the Git commit, the hash of the exported tree, step count,
license filenames and the first matching task per surface. A missing license
means the root filename filter found no match. Three downloads exceeded the
50 MB cap (Bevy, WezTerm and Recharts). The filter also excluded xsv for
lacking a workflow run step and date-fns for its license filename.

Download only the selected revisions into a new temporary directory.
The optional second argument fixes the commits and verifies the export
digests. Omitting it would sample today's heads and start a different study.

```sh
d=$(mktemp -d)
python3 -B "$f/sample.py" "$d/export" "$f/pins.json"
cmp "$d/export/pins.json" "$f/pins.json"
python3 -B "$f/reader.py" "$d/export"
cmp "$d/export/static.json" "$f/runs/static.json"
cmp "$d/export/roster.json" "$f/roster.json"
(cd "$d/export" && sha256sum inventory/*.json) | cmp - "$f/inventory.sha256"
```

The download uses GitHub source archives. The study read public MIT, ISC
and Apache-licensed code locally for inspection and retained measurements,
pointers and task names. The published files do not include upstream trees.

## Repeat the agent task

Prepare separate directories containing only the selected trees, roster.json
and [prompt.md](prompt.md). Add inventory/ only to the assisted arm. Use
fresh agents, same model and limits, with the registered launch sequence.
Keep the reference reader separate and blind. Validate submission keys and
tree hashes, seal the answers, then compare with the reference. A new agent
reading is a replication. Only the saved responses and static measurement
are expected to replay exactly.

## Additional checks

From the same checkout, run these commands to inspect first leads and
alternate readings of the disputed cases. Compare with the [independent
recount](recount.txt). The additional measurements leave the registered
grader untouched.

```sh
python3 -B "$f/diagnostics.py"
python3 -B "$f/sensitivity.py"
(cd "$f" && sha256sum -c submissions.sha256)
```
