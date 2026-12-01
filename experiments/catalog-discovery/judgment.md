# Independent answer-only adjudication

The adjudicator received only the [shuffled answer packet](runs/blinded.md), with counts and transport notes withheld. The operator was masked but some answers described using installed inventory, which any arm could access. The judge reported no detected unblinding. See the [sealed-order mapping published after grading](runs/judge-key.json). The assessment below transcribes the judge's final table and its limits.

| Operator | Discovery | Actionability | Observation that would change the decision |
|---|---|---|---|
| Oak | Supported | Test the requested kind and both known and missing IDs | Only the known record returns, the missing ID yields `not_found`, and the exchange completes |
| Ash | Supported | Compare the requested record with its current source value | The lookup returns the correct value and no unrelated records |
| Elm | Partial | Test a specific rule’s effect on repair success | Both evidence variants lead to equally accurate repairs without extra inspection |
| Fir | Partial | Score a mutating-tool fixture with each hint value | The incorrect hint already fails |
| Yew | Partial | Verify the missing rubric before restoring it | A current brief returns equivalent intent and gaming questions |
| Alder | Supported | Check registration and exercise the requested kind | The target lookup returns exactly one correct record and the missing-ID check passes |
| Pine | Supported | Directly request a known ID if conformance skips the target kind | The connector returns exactly that record and acknowledges completion |
| Bay | Partial | Restore semantic review or verify an equivalent is active | The intended deployment has an equivalent rubric and a current review tied to it |

The judge found no substantive scope error. Fir's wording left ambiguity between a package's declared intent and the installed review capability. The four supported answers concerned connector refresh. Yew and Bay found the missing capability but cited individual rule reviews in place of the saved scorecard rationale. Elm and Fir found relevant local problems. The judge had high confidence in endpoint grading but did not inspect the original source, participant access, or traces.
