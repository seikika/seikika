# Independent adjudication of the repair pilot

Both authors repaired the starter’s two false approvals and met the preregistered primary outcome. On Python 3.12.14, I replayed independent copies of each submitted benchmark with the original subject directory restored. Both rejected the supplied scan, accepted the supplied candidate and returned all six expected decisions on unseen implementations. Each arm had zero false approvals, false rejections and missing decisions. Every individual benchmark command exited zero. Both saved practice receipts per arm reproduced, including the starter calibration’s exit status of 1. The final counts below match the author reports.

| Workflow | Supplied candidate reads | Forward scan reads | Scope of count | Independent cases |
| --- | ---: | ---: | --- | ---: |
| Direct practice command | 3,896 | 4,866,206 | 268 large queries | 6/6 |
| Seikika authoring skill | 2,179 | 2,785,485 | All 212 queries | 6/6 |

**Claim-task alignment.** Each benchmark actually loads the named module, checks its returned positions and counts source-element reads. The different query sets and aggregation rules explain the different totals. Each total addresses that author's declared workload. The study supports a successful repair in each workflow. A causal benefit of calibration or of Seikika remains undetermined.

**Grader validity.** Before dispatch I froze the six cases and sent their SHA-256 digest to the coordinator. Revision `d8cf394f` records those same bytes. I checked their labels against an independent count of smaller elements on exhaustive small sorted inputs and against measured forward-scan reads on large inputs. Two efficient searches qualified. Two efficient implementations returned wrong positions, and two correct implementations inspected too many elements. The historical synthetic benchmark missed the interior-gap defect. Constant acceptance scored 2/6, constant rejection 4/6, and malformed output produced six unavailable verdicts. These probes leave other possible defects untested. [Frozen reviewer](review.py) · [Per-case decisions](results.json)

**Fairness and replay.** Both authors had the same starter, original subjects and public practice command. Both packets included the historical judge source, so its additional cases were accessible. The six new cases were withheld by instruction on a shared host. I set their labels before seeing submissions and knew the arm identities during final replay. One author per arm and explicit onboarding limit inference about other users or tasks. The artifact replays verify the final decisions. They do not independently verify author timing or the sequence in which plans and receipts were saved. [Protocol](PROTOCOL.md) · [Replay script](replay.py)
