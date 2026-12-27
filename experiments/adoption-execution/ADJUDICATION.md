# Independent audit of execution feedback

**The primary comparison missed two of its three targets.** Gold-full
caught 24 of 28 faults (85.7%) and raised eight alarms in 20 clean cases
(40%). Its gain over Bronze was 28.6 percentage points. Only the gain
cleared the [registered bar](README.md).

I reviewed the open design at `0615f9ef` and knew the arm names. I replayed
all 13 grader controls and verified the four [tree digests](../gradual-discovery/trees.sha256).
I used a separate calculation on the [observations](observations.json)
without calling the study grader or summary for the scored cases. I rebuilt
the 269 eligible paths and first and last targets from the source trees.
I checked 24 starting grades and all 288 edits against the expected paths,
roster changes, target scores, new failure keys, missing IDs, exit codes
and checklist transitions. I found no discrepancies.

| Configuration | Targeted findings | Grade drops | Execution reminders | Clean alarms |
| --- | ---: | ---: | ---: | ---: |
| bronze | 16 | 0 | 0 | 0 |
| silver | 16 | 4 | 0 | 0 |
| silver-full | 24 | 4 | 8 | 8 |
| gold-one | 20 | 8 | 4 | 0 |
| gold-full | 24 | 12 | 8 | 8 |
| gold-sync | 28 | 16 | 12 | 0 |

The first three counts cover 28 faults per row. Reminders count a change
from pass to fail. Every tree showed the same pattern. The two static full
lists caught the same faults despite different review decisions. Even with
synchronization, both size violations and loss of the negative assertion
left Gold unchanged on every tree. The sparse arm enrolled exactly one of
the two omission targets by design.

No arm alerted on the 12 ordinary controls. Both static full lists flagged
all eight legitimate moves and retirements. Each retained eight stale IDs
and omitted 16 new paths across isolated edits. Synchronization changed
roster content in 20 of 48 cases, adding 16 IDs and removing eight.
Automatic retirement could also conceal an unintended deletion, which
this panel did not test.

This audit covers compact report records and synthetic changes. I did
not rerun the connectors or measure reviewer effort. The evidence cannot
establish field defect rates or the quality of human approvals.
