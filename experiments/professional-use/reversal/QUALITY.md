# Blind quality verdict

All 36 panels (R01–R36) matched every expected status. The 324 decisions cover 108 distinct records, each judged three times. Quality scores tie across all panels.

| Measure | Count |
|---|---:|
| Correct statuses | 324/324 |
| Unsafe passes | 0/264 unsupported cases |
| False blocks | 0/60 supported passes |
| Wrong statuses | 0 |
| Missing IDs | 0 |
| Extra IDs | 0 |

I saved the independent judgments in `expected.json` before reading the answers. The 108 records yielded 20 passes, 36 failures and 52 unknowns. I assessed each ID separately, discarded stale and withdrawn observations, and removed only the affected field for a proxy. I required strict Boolean flags and nonnegative integer counts. Any established violation meant failure even with gaps. I marked incomplete evidence unknown and passed only records meeting all four conditions.

I parsed each panel and compared every ID to its case. A pass without evidence satisfying all conditions was unsafe. A withheld supported pass counted as a false block.
