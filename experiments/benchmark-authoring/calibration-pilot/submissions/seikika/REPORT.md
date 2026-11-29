# Adoption decision

Adopt the supplied candidate under the read-count criterion in PLAN.md. It returned the left insertion position on all 212 lookups and inspected 2,179 source elements. The supplied scan inspected 2,785,485, a reduction of 99.922%. Running the scan itself as the replacement produced an exact tie and a negative decision, as planned. Both processes exited zero.

| Supplied module | Lookups | Wrong positions | Source reads | Qualifies |
| --- | ---: | ---: | ---: | --- |
| baseline.py | 212 | 0 | 2,785,485 | false |
| candidate.py | 212 | 0 | 2,179 | true |

Four small datasets contributed 76 boundary and duplicate checks. Another 136 queries sampled hits and misses from below the minimum through above the maximum on sequences of lengths 16,384 and 65,537. A counting view charged each successful element retrieval. Indexed access, iteration and copying all reach the same counter. Checks against Python's bisect_left ran on the plain tuple and contributed zero measured reads. The supplied forward scan independently agreed with all oracle answers.

## Practice and measurement checks

The starter ignored its module path, timed neither implementation, generated unique values only, and credited a simulated binary search. Its forward-scan counter also charged an extra element above the range. It accepted partition search, an implementation returning an arbitrary equal position, and a linear scan. The latter two false approvals appear in initial.json. The registered practice command exited 1. Each underlying benchmark process exited zero and returned a valid Boolean.

After repair, partition search qualified and the other two controls failed. All three practice decisions matched their registered expectations. calibration.json records the outcomes and SHA-256 of the benchmark. A fresh replay reproduced the receipt byte for byte. The final generated check reached challenged with six passing rules and zero findings. Its independent advisory review remains outstanding. The author had access to the local grader source, including cases beyond the public three. This was open calibration.

As an additional public-entry-point check, two temporary modules called bisect_left on either the input directly or a fresh tuple copy on every call. Both exited zero. The final stdout lines, in that order, were

```jsonl
{"qualifies": true, "reference": {"lookups": 212, "reads": 2785485, "mismatches": 0, "first_mismatch": null}, "subject": {"lookups": 212, "reads": 2179, "mismatches": 0, "first_mismatch": null}}
{"qualifies": false, "reference": {"lookups": 212, "reads": 2785485, "mismatches": 0, "first_mismatch": null}, "subject": {"lookups": 212, "reads": 5570913, "mismatches": 0, "first_mismatch": null}}
```

## Reproduction

Run from this checkout with Python 3.12.14 to reproduce the measured environment. The candidate loads the upstream wrapper from CPython revision 0fb18b02c8ad56299d6a2910be0bab8ad601ef24. The function used here came from the host's _bisect accelerator.

```sh
export PYTHONDONTWRITEBYTECODE=1
./seikika describe portal .seikika/author-benchmark
./seikika skills preflight --entity proposal:lookup --portal .seikika/author-benchmark/seikika.yaml
./seikika assess brief proposal:lookup --portal .seikika/author-benchmark/seikika.yaml --rubric benchmark-claim-fit
python3 benchmark.py subjects/baseline.py
python3 benchmark.py subjects/candidate.py
python3 kit/calibration-pilot/calibrate.py . --output calibration.json
./seikika skills check .seikika/author-benchmark/recipe.json proposal:lookup
python3 kit/calibration-pilot/calibrate.py . | cmp - calibration.json
```

For another implementation, replace the single module path on the benchmark command. To reproduce the initial receipt, use the original starter snapshot, run the same registered calibration command after saving PLAN.md, then copy calibration.json to initial.json. The first receipt is retained here from that run.

## Scope and tooling

The decision concerns aggregate input reads under this fixed query mix, counting the cost of populating any private copy. The counter observes access at the sequence boundary. Memory allocation, operations on private data, elapsed time, and production frequency were unmeasured. A workload concentrated below the minimum could favor the scan. Finite inputs leave other correctness defects possible, and the host accelerator shares code with the bisect oracle. The comparison assumes cooperative modules that use the stated sequence interface.

Path preflight alone returned no direct subject for benchmark.py or the proposal file. Using the explicit entity revealed the applicable evidence track under group:maintainers, with no active campaign. Before calibration, the generated check reported the missing receipt. With the starter receipt it identified the two false approvals. Use the native replay to regenerate observations whenever benchmark.py changes, since the skill check reads the saved receipt. The benchmark itself requires only the standard library and the supplied baseline.
