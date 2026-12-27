# Independent audit

I reviewed the open protocol at f68dae66 and regraded the saved CLI
projections independently. I knew the scenarios. I did not rerun the CLI.

I enumerated the 269 original primary-extension paths in the four source
trees and reconstructed the edited bytes. All 80 observed and intended
digest pairs matched. Counting newline bytes plus any unterminated last
line reproduced every recorded count. I checked retirement approval
against the protocol and compared exact path and verdict maps. Each
tree had nine incorrect reports and eleven correct ones.

I recomputed all 15 pooled confusion matrices before comparing with
`summary.py`. All matched. On each tree execution caught three errors
without a false alarm. Core caught four and flagged one correct report.
Broad caught all nine and flagged eight correct reports. No registered
bundle met both gates. With nine errors per tree, a single miss already
puts recall below 90%.

For the separate enrollment replay I compared paths and membership
changes, subtracted baseline findings and checked target IDs, including
language assignment evidence. Silver and archived Gold agreed on all
48 edits. Each caught 28 faults with zero alerts on 20 clean changes.

The repeated failure pattern across trees limits generalization. A stale
digest can accompany a correct decision. The two deletion cases require
external knowledge of permission. The mutation probes the same boundary
as the planted policy change. These findings support scoped warnings
while leaving their field accuracy open.
