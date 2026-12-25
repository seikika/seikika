# Independent adjudication of the two primary trials

**Both trials missed their registered targets.** I reviewed the frozen
[protocol](README.md) at `c15fd09d` and independently recomputed the
decisions from the original mutation stream and [case records](observations.json).
I used a separate calculation in the same workspace. I knew the arm labels.
This audit excludes later fixture repairs.

## Fixture sensitivity

I checked the 834 mutation keys and replacements against the original
rule inventory. I required a pass/fail reversal and a false assertion in
the same inventory. Both arms witnessed the same 781 constant edits.
The default suite explicitly rejected 566. The full suite rejected 574,
short of the required 781. Of the other 207, 60 produced evaluation errors
alone and 147 left the tests green. Eleven constant edits lacked witnesses.

All eight additional explicit rejections already produced a missing-key
error in the default suite. For example, forcing `maintainer-skill/has-evals`
to true removed the evidence that a default assertion tried to read.
The added tests improved the evidence for rejection. Counting any test
failure instead gives both arms 634 of 781.

Both arms explicitly rejected six of 15 witnessed boundary edits. Another
27 lacked a witness. A missing witness leaves behavior at the boundary open.

## Repository replay

I checked all 108 records against the expected subject and rule keys,
excluding failures already present at baseline. Every grade detected 16 of
24 faults and raised zero alarms across 12 clean changes. Gold missed 90%
recall and gained zero percentage points over bronze against a target of 20.
The false alarm rate passed the registered limit on this sample.

The monitored rules detected both size violations, the new language and
the lost assertion. Only the new language lowered the gold adoption grade.
Every arm missed the excluded source and the dormant policy copy. Some
review findings were already open at lower grades and could not count as
new alerts.

All three grades shared one automated policy per source tree and differed
in synthetic review state. These repeated probes measure automatic feedback.
They cannot rank independently built implementations or establish maintenance
cost, reviewer quality or preference.
