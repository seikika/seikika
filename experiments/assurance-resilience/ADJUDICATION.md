# Independent adjudication

I reviewed the design openly before the trial. I independently regraded
the saved evidence without running the CLI again or importing the runner,
grader or summary. Commit bfeaedf3 registered the design. Its child
3e315aea added only the baseline. The digest in the observations matches
those committed bytes. Git alone cannot establish when a random number
was first drawn or rule out discarded draws.

All four source digests matched. I enumerated 269 primary paths, replayed
the seed from the saved observations and checked every selected path,
new filename, relaxation and exception. All 64 baseline profiles matched
their recorded factors and scores. I checked each coverage ID set, test
failure set and target state against the expected roster and rule changes.
All 1,024 planted decisions and 128 controls agreed.

For each package separately, I compared every higher detection count
with every lower one and credited predictor ties by half. Both packages
gave the same results.

| Tree | Best rival (local) | Assurance | Gain |
| --- | ---: | ---: | ---: |
| ky | 0.8636 | 1.0000 | 0.1364 |
| anyhow | 0.8462 | 0.8846 | 0.0385 |
| ripgrep | 0.8636 | 1.0000 | 0.1364 |
| node-rs | 0.8600 | 0.9200 | 0.0600 |

Escapes fell from 76/128 to 168/384, 108/384 and 16/128. No control
alerted. The registered five-point gain failed on anyhow for both
packages. There, three of four sampled original IDs fell outside the
partial roster, making enrollment especially influential.

Of 32 matched pairs per factor per package, full enrollment added one
detection in 16 pairs, two in eight and three in eight. Boundary
fixtures and refresh each added one detection in every respective
pair. Approval changed none. Every top profile missed the exceptional
value. These results favor extending the checks under the registered
decision rule. Shared targets and analogous mutants limit independent
replication. The same predictors can be displayed in either architecture.
