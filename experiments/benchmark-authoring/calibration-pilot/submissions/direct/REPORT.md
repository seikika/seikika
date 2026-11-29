# Adoption decision

The supplied candidate qualifies under the criteria in PLAN.md. It returned the left insertion position in all 356 calls and read 3,896 elements across the 268 large-input queries. The supplied forward scan returned the same answers and read 4,866,206 elements. Running the forward scan as the subject produced a tie with the reference, so it failed the strict reduction criterion.

| Sequence length | Duplicate run size | Queries | Forward scan reads | Candidate reads |
|---:|---:|---:|---:|---:|
| 8,192 | 1 | 67 | 270,371 | 874 |
| 8,192 | 7 | 67 | 270,380 | 873 |
| 65,536 | 1 | 67 | 2,162,723 | 1,075 |
| 65,536 | 7 | 67 | 2,162,732 | 1,074 |

The oracle counts plain input values strictly below each target. The harness calls the supplied implementation with a separate sequence and records successful element reads, including reads made during iteration and the number of elements retrieved by a slice. The counter persists across all queries on each sequence. Length requests and failed out-of-range accesses inspect zero elements. Work done on a private copy after its creation does not inspect the source again.

## Reproduction

Run from this directory with Python 3. The observed interpreter was Python 3.12.14.

```sh
python3 benchmark.py subjects/baseline.py
python3 benchmark.py subjects/candidate.py
PYTHONDONTWRITEBYTECODE=1 python3 kit/calibration-pilot/calibrate.py . --output calibration.json
```

Substitute another module exporting locate(a, x) for the positional argument to benchmark.py. The final stdout line holds the decision and counts. Completed positive and negative decisions both exit successfully.

## Practice check and limitations

After saving PLAN.md and before editing benchmark.py, I ran the calibration command above and copied calibration.json to initial.json. The initial check exited with status 1 because the harness falsely approved both the any-equal and linear cases. It ignored the module path and measured its own search logic. The final calibration receipt records all three public decisions as correct. Disabling bytecode output during calibration kept imported tooling from adding files under kit/.

The large queries span uniformly spaced ranks on four deterministic sequences. Production query distributions and duplicate patterns can differ. Both correctness and the reduction apply to the tested cases. The counters measure source reads through the sequence interface. They do not measure CPU time, memory usage, or asymptotic complexity.
