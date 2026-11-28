# Assessment handoff preflight results

These runs used deterministic fixture reviewers. They exercised the transport and verification boundary of the benchmark and measured local adapter commands. The scored comparison waits on fresh agents, a pinned external task corpus, and independent adjudication.

| Run | Native checklist | CSV with a scripted join | Seikika intake |
| --- | ---: | ---: | ---: |
| Pilot 1 | 11/11 | 11/11 | 10/11 |
| Pilot 2 | 15/15 | 15/15 | 15/15 |
| Final preflight | 15/15 | 15/15 | 15/15 |

Each denominator is a fixture scenario. Every case checks ready, rejected, and unreturned counts. The final candidate also checks that ready receipts preserve the exact returned per-criterion verdicts. The harness saves per-command exit status, elapsed time, stdout and stderr, plus each arm's dispositions.

## Learning and changes

1. Pilot 1 rejected stale and conflicting returns. Its whole-tree equality check also rejected two legitimate judgments after an unrelated commit. Both scripted rivals preserved those judgments. Keep the original result to document the cost of an overly broad freshness check.
2. Pilot 2 reused a packet across an unrelated Git change and rejected changes to original citations, reviewer evidence, or the destination review. Missing evidence paths also kept the case open. The fixture repositories used real Git objects. The adapters agreed on all 15 scenarios.
3. The first real Seikika integration caught an unbounded queue limit represented as JSON null. The script now treats null as unbounded while enforcing the explicit cohort ceiling. The final integration verified a native fresh assessment after an unrelated commit, and rejected changed queue bytes, an unexpected reviewer, a missing Git revision and symlink evidence. The additional controls distinguished a returning assignment from a read-only control and surfaced a changed control with a nonzero exit.

## Machine observations

| Final adapter | Median command or adapter time | Median emitted bytes |
| --- | ---: | ---: |
| Native checklist | 0.19 ms | 218 |
| CSV with a scripted join | 25.65 ms | 784 |
| Seikika intake | 75.11 ms | 4,372 |

Each row summarizes 15 scenarios. Native and CSV timing covers the adapter including its output write, and Seikika timing sums the issue and receive subprocesses. The byte counts include the adapter's output artifacts, or the issue and receive streams in the Seikika arm. These artifacts carry different amounts of provenance. CLI collection, human work, provider token use, and reviewer wait are outside these timings. The Seikika adapter was slower and emitted more bytes in this preflight. The data supports testing whether the versioned packets reduce operator or reviewer effort in a scored run.

## Reproduce

From the repository root, build the normal Seikika CLI and use two fresh output directories.

```sh
python3 experiments/assessment-improvement-ab/preflight.py --output /tmp/assessment-preflight
python3 experiments/assessment-improvement-ab/smoke.py --output /tmp/assessment-smoke \
  --seikika target/debug/seikika
```

The [preflight registration](README.md) records the guardrails. The [scored benchmark design](../../docs/audits/assessment-improvement-benchmark.md) defines the external correctness and cost comparisons.
