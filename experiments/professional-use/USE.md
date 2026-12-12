# Independent review of use and feedback

**12 of 12 sessions meet the concrete feedback criterion for all three methods.** I counted a method only when the feedback tied a specific aid or difficulty to a row in that view and the submitted answer supported the account. I checked all 54 row references across the 36 method discussions. All matched. A choice or a generic format preference alone would have been insufficient.

The repository copy links to the compact session records. The study archive retains the original links and individual files.

## Receipt checks

I used only [the session manifest](observations.json) and the files under sessions 11–22. Its SHA-256 digest is `534caa65b30d69a4190644430e113f9e7a6aad13d95e1d35313da874369d2ba6`. All 84 listed SHA-256 values match the file bytes. The manifest covers exactly the seven files in each directory. The recorded `time_ns` values and, separately, the filesystem modification times put every session in the same strict sequence.

1. View 1, answer 1, view 2, answer 2, view 3, answer 3.
2. Feedback containing choice, grounds and recognition, 4.92–6.44 seconds after answer 3.

Every view contained nine rows. Each answer's `raw` JSON contained decisions for r1 through r9, giving 324 decisions. Each session showed each format once on the same task. M denotes Markdown guidance, P denotes Python with field results and Y denotes YAML with field diagnostics. Across the 216 P and Y rows, submissions differed from displayed results 56 times, 28 in each format. All 56 became unknown on evidence grounds, comprising 24 stale observations, 8 withdrawals and 24 scope limitations. This supports active judgment beyond copying a displayed result.

## Session evidence

Each session link opens its original feedback. The three columns give the actual presentation order. Each row reference points to the same session's `viewN.json` body and `answerN.json` raw decision, where N is the column number. U means unknown and F means fail. The last column records the chosen position and format.

| Session | 1 | 2 | 3 | Choice |
|---|---|---|---|---|
| [11](observations.json) | M r2 project name insufficient → U, r1 one deselection → F | P r3 separated zero passes from invalid count → F, r5 stale failure → U | Y r2 mismatch and two gaps → F, r5 wrong type → U, r4 withdrawn pass → U | 3 Y |
| [12](observations.json) | Y r5 stale failure → U | M r1 project warning → U, r7 deselection despite scope gap → F | P r9 Boolean pass count rejected → U, r2 project-only pass → U | 2 M |
| [13](observations.json) | P r5 stale routing failure → U | Y r6 false failure route and two gaps shown → F | M r4 enrollment insufficient → U, r5 current conflict decisive → F | 3 M |
| [14](observations.json) | Y r8 withdrawn pass → U | M r9 label insufficient → U, r8 roster contradiction → F | P r8 separated visibility failure from two gaps → F, r1 stale failure → U | 2 M |
| [15](observations.json) | P r7 summary-only pass → U | M r6 manually checked types, zero reviews decisive → F | Y r8 retention mismatch and two gaps shown → F, r7 withdrawn pass → U | 3 Y |
| [16](observations.json) | M r8 enrollment warning prompted destination check → U | P r2 separated zero acknowledgments from invalid conflicts → F, r3 stale failure → U | Y r4 route mismatch and two gaps shown → F, r6 withdrawn pass → U | 3 Y |
| [17](observations.json) | M r7 manually spotted Boolean count → U | P r7 numeric readability flag flagged → U, r8 withdrawn pass → U | Y r6 minimum, zero and type error shown → F, r9 label-only pass → U | 3 Y |
| [18](observations.json) | Y r6 zero reviews and invalid private count shown → F | P r7 withdrawn pass → U | M r7 summary warning → U, r6 strict rule rejected Boolean reviews → U | 3 M |
| [19](observations.json) | P r4 withdrawn pass → U | Y r3 unfinished suite and two gaps shown → F | M r8 project warning → U, r7 one deselection decisive → F | 3 M |
| [20](observations.json) | M r5 manually spotted numeric retention flag → U | Y r6 review type diagnostic → U, r7 summary-only pass → U | P r6 separate lists isolated zero reviews despite invalid private count → F | 2 Y |
| [21](observations.json) | P r3 stale failure → U | Y r7 Boolean count diagnostic → U | M r4 example prompted direct reading-order check → U | 3 M |
| [22](observations.json) | Y r3 stale failure → U | M r2 enrollment example prompted queue verification → U | P r6 route failure separated from two gaps → F, r8 enrollment-only pass → U | 2 M |

## Recognition and limits

All 12 answered recognition and denied product recognition. I found no specific product guesses or explicit attribution of a method to a product in the views or feedback. Formats were recognizable. The YAML identifiers use example.org. Some selection records also name Python and Rust as evidence sources. A participant could infer method families, and the sessions alone cannot exclude outside exposure.

Each format appeared four times in each position. MPY, YMP and PYM occurred three times apiece, PMY, YPM and MYP once apiece. Choices by position were 0 first, 4 second and 8 third. Six of nine records recurred across all three views in every session when comparing facts and notes without row numbers or diagnostics. Each session contained 14 distinct records across 27 decisions. Practice, repeated evidence and recency could affect choices. The receipts cannot establish the cause of a preference.

The manifest permits an internal consistency check. Without an independently trusted digest or signature it cannot authenticate provenance. The timestamps establish recorded sequence. They do not establish when an opinion formed or whether each participant read every line. The evidence supports use of the supplied views and results. It does not demonstrate independent execution of code, participant independence or access restrictions outside these files.
