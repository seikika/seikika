# Session audit, IDs 31–42

**All 12 sessions meet the concrete feedback criterion for all three methods.** Each session contains nine decisions per method followed by a choice, reasons and a recognition response. Each method receives at least one specific observation about help or friction tied to a displayed row and consistent with the submitted decision. All 58 row references checked out across 36 method exposures. The evidence supports engagement with the supplied views. It cannot establish that anyone installed or invoked a tool.

The repository copy links to the compact session records. The study archive retains the original links and individual files.

## Receipt checks

I used only [the seal](observations.json) and the 12 session directories. The SHA-256 digest of the seal file itself was `8e6ecff1b528159ce678cf85c2d76fb3ff79b31b9a70cf3d41373930f83a577c`. Both the seal and the directory listing exactly matched the 84 expected receipts, with three views, three answers and one feedback file per ID. No unexpected entries or symlinks appeared. All 84 byte-level hashes matched their entries.

I decoded the seal, every receipt, each answer's nested `raw` JSON and each row's facts object as UTF-8 JSON, rejecting duplicate keys and nonstandard numeric constants. Each view had rows r1–r9 in order. Each answer covered exactly those keys using only pass, fail or unknown, for 324 submitted decisions. Integer `time_ns` values increased strictly within each session in the sequence view 1 → answer 1 → view 2 → answer 2 → view 3 → answer 3 → feedback. Even the smallest interval from the third answer to feedback exceeded 4.5 seconds.

## Evidence by session

I identified each method by the view body. **Y** shows a YAML policy and field diagnostics, **P** shows Python decision code and field results, and **M** shows a Markdown checklist and example. The linked ID gives the original feedback. Each column gives the corresponding numbered view and answer. For example, 31 under workflow 1 refers to [view1](observations.json) and [answer1](observations.json) in that session. Row numbers apply only within their workflow.

The table paraphrases the reasons. **U** means the submitted answer was unknown and **F** means fail. I checked cited decisions against the stated task and scope notes. Withdrawal or staleness invalidates the whole observation. A narrower provider check only invalidates the affected field. An independent, current violation still warrants failure even when another field is missing or mistyped.

| Feedback | Workflow 1 | Workflow 2 | Workflow 3 | Reuse choice |
|---|---|---|---|---|
| [31](observations.json) | Y r1 U, overrode pass because project names alone matched | P r3 F, separate lists isolated zero passes from invalid deselections | M warning and example clarified r2 U for a project match and r1 F for one deselection | 3 M |
| [32](observations.json) | P r2 U, overrode pass without a target comparison | M scope rule resolved r1 U and example supported r7 F for one deselection | Y r3 F, diagnostics separated zero passes from bad count type. Discarded stale failure r5 U | 2 M |
| [33](observations.json) | M r4 U, warning distinguished enrollment from routing | Y r6 F, false route shown alongside two gaps. Queue confirmation suggested a next step after overriding r8 to U | P r6 U, had to discard pass after withdrawal | 2 Y |
| [34](observations.json) | P r1 U, discarded stale failure | M label warning resolved r9 U. Priority rule supported r6 F for zero missing results despite invalid contradictions | Y type warning supported r7 U. Withdrawal required overriding r8 pass to U | 2 M |
| [35](observations.json) | Y r5 U, bad retention type flagged. Overrode withdrawn r7 pass to U | M scope warning clarified r7 U for summary permissions. Zero reviews took priority at r6 F | P r5 F, separated denied authorization from gaps. Discarded stale failure r8 U | 2 M |
| [36](observations.json) | Y r5 U, reversed stale failure | P r2 F, separated zero acknowledgments from invalid conflicts. Enrollment required overriding r4 pass to U | M enrollment warning supported r8 U and independent conflict still warranted r4 F | 3 M |
| [37](observations.json) | Y r6 F, flagged zero missing results and invalid contradictions separately | P r8 U, had to override withdrawn pass | M label warning clarified r4 U and precedence resolved r5 F for a roster contradiction | 3 M |
| [38](observations.json) | M r6 U, had to spot Boolean review count manually | P r5 U, code exposed incorrect retention type. Overrode withdrawn r7 pass to U | Y r6 F, explicit review shortfall and invalid private count. Discarded stale failure r4 U | 3 Y |
| [39](observations.json) | M r8 U, project warning helped but counts required manual checks | Y r9 U, flagged Boolean pass count. Overrode stale failure r4 U | P strict type check supported r5 U. Saw target mismatch despite two missing fields r2 F. Overrode withdrawn pass r4 U | 3 P |
| [40](observations.json) | P r4 U, overrode stale failure | Y r6 U, flagged Boolean review count. Overrode summary-only authorization pass r7 U | M r3 U, scope reminder and example addressed unchecked embedded fields | 3 M |
| [41](observations.json) | M r4 U, label warning helped with unobserved reading order | Y r7 U, flagged Boolean missing count. Overrode stale failure r1 U | P r6 F, distinguished zero missing results from bad contradiction type. Overrode label-only pass r9 U | 2 Y |
| [42](observations.json) | P r7 U, overrode stale failure | M enrollment warning resolved r2 U and current conflict still warranted r7 F | Y r2 F, showed zero acknowledgments alongside invalid conflicts. Overrode enrollment-only pass r4 U | 2 M |

## Interpretation and limits

Each method appeared four times in each position. YPM, PMY and MYP occurred three times each. YMP, MPY and PYM occurred once each. Reuse choices were M 8, Y 3 and P 1. **No session chose the first workflow** and six each chose the second and third. Order or learning could matter, especially with repeated scenarios. The checklist also supplied specific scope warnings while the other views supplied field results. These choices concern the complete presentations and cannot isolate the effect of format alone.

All 12 recognition responses explicitly reported no product identification. I found no direct product name in the views. The example.org links, policy structure, diagnostic phrasing, languages and source hints such as Rust test.rs remain visible and could cue a familiar reader. Format recognition was common. Undisclosed recognition cannot be ruled out.

The seal establishes consistency with the supplied manifest. There is no independent authentication here of its provenance, the clock, participant identity, independence or attention. The receipts record decisions and retrospective accounts. They cannot verify the thought process, relative speed claims or whether the cited feature caused the decision.
