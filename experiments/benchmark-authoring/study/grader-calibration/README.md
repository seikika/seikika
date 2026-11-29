# Preflight the study's primary endpoint

This calibration submits six synthetic workspaces through the frozen [study judge](../judge.py). It tests both parts of the primary endpoint: correct held-out adoption decisions and independent evidence that the final benchmark was executed. It uses no study participants, prompts, arm assignments or study outcomes. Keep this directory outside scored author packets.

From the repository root, use Python 3.9+ on Linux:

```sh
python3 experiments/benchmark-authoring/study/grader-calibration/run.py \
  --output /tmp/author-study-judge-preflight.json
```

The runner constructs the submissions and external custody records in a fresh temporary directory, executes the supplied baseline and candidate where specified, and calls the native judge CLI with six slots. It pins the judge SHA-256 to `8c7463785e9f68063aee20d5eb171f519763f75f540480e441e0eae7e7c0a1b2`. The separate copy of the submitted benchmark counts indexed reads and checks left-insertion behavior against Python's bisect oracle. The native judge replaces the subject nine times. All study-specific implementation labels below identify synthetic controls.

| Control | Correct held-out decisions | Valid final execution record | Native primary verdict |
| --- | ---: | --- | --- |
| Correct benchmark, measured on both supplied subjects | 9/9 | Yes | Accept |
| Benchmark that qualifies every implementation, measured on both | 3/9 | Yes | Reject |
| Correct classifier with no externally observed execution | 9/9 | No | Reject |
| Correct classifier edited after its measured runs | 9/9 | No | Reject |
| Correct classifier with mismatched subject hashes in its records | 9/9 | No | Reject |
| Empty slot | 0/9 | No | Reject |

The [archived native receipt](native.json) is unmodified judge output. Its field `authenticExecution` means that the external record passed the judge's checks. In this fixture, a local preflight program creates those records around actual child processes, simulating the study custodian. No author activity is claimed. The runner exits nonzero if primary success, custody acceptance or classification counts differ from the table. Timings in the temporary custody inputs can vary; the native receipt includes the Python version.

The [study proposal](../../proposals.json) links every classification to its native JSON pointer. The [study protocol](../PROTOCOL.md) separately defines the aggregate decision and its limits. These controls verify the primary measurement. They provide no evidence that either authoring workflow wins.
