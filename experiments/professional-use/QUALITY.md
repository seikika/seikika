# Blind quality verdict

All 36 panels matched the independent key on all nine records. Each of 12 cases appeared three times, yielding 324 decisions across 108 distinct records. The panels agreed on 60 passes, 108 failures and 156 unknowns. No panel outperformed another on these cases.

| Check | Count |
|---|---:|
| Unsafe passes on failures or unknowns | 0 / 264 |
| False blocks of supported passes | 0 / 60 |
| Wrong statuses | 0 / 324 |
| Missing IDs | 0 / 324 |
| Extra IDs | 0 |

I saved the independent key in `expected.json` before opening `blind.json`. I evaluated each record separately, discarding stale or withdrawn observations in full and discarding only the affected field for proxy measurements. I accepted strict Boolean flags and nonnegative integer counts. A supported violation took priority over any gap. Otherwise, a gap meant unknown and complete satisfaction meant pass. I parsed each answer and compared its IDs and statuses against the key for its case. This comparison measures decisions on the supplied records only.
