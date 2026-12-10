# Language in the report

Language and Unit became core kinds in D01M9CRSW2S96VQCG91H9CDSGZN, but the report showed them as meta-catalog entries with raw ids. This pass makes what the code is written in a first-class answer in the report: the share of each language on the Overview, Language and Unit beside the code they describe, and a crate's languages and tools on its own page. The procedure is [design-audit](../../plugins/seikika-operator/skills/design-audit/SKILL.md), and the rubric is [references/rubric.md](../../plugins/seikika-operator/skills/design-audit/references/rubric.md). Each round's panel was three fresh auditors who saw only the screenshots, `metrics.json`, the tasks and the rubric. The implementer scored nothing.

**Result.** Rounds 5, 6, 7 and 9 passed, round 9 on the final code: every auditor succeeded at all five tasks, no median is below the baseline, and no auditor raised a severity-3 or severity-4 finding. In the baseline, the task asking which languages no profile covers failed for all three auditors, and the other four were partial. Ten medians rose: answer first went from 1 to 3, data integrity from 1 to 3, and hierarchy and honest states from 2 to 3. The story probes pass on regenerated fixtures, and no route has a serious axe node. Rounds 1, 4 and 8 failed and were fixed (round 8 on the repository's status, buried under the inventory, which round 9's status line answers); the severity-2 findings that remain are in [Findings left open](#findings-left-open).

## Scope

| Item | Value |
|---|---|
| Surface | The offline report (`seikika report -o web`) |
| Base | `ce995a5` on `main` |
| Portals | Seikika for Seikika (S4S, 45 languages, 102 units) and the OpenFGA example (16 languages, 2 units), which gains a `languages:` section here |
| Routes | S4S: `#overview`, `#catalog`, `#catalog/Language`, `#catalog/Unit`, `#entity/language:rust`, `#entity/unit:cargo/crates/seikika-languages`, `#entity/crate:seikika-languages`. OpenFGA: `#overview`, `#catalog`, plus `#catalog/Language` and `#entity/language:go` after the change |
| Viewports | 1280×800 and 390×844, light and dark, plus a full desktop page |
| Probes | `pnpm storybook:probe` before each panel and on the final code: 190 stories × 4 views (760) through round 3, 193 × 4 (772) from round 4 |

| Task | Reader | Question |
|---|---|---|
| T1 | Engineering lead | What is the repository written in, and which language has the largest share? |
| T2 | Platform owner | Which languages have files that no profile covers, and how many files? |
| T3 | Crate owner | What is `seikika-languages` written in, and which tools check it? |
| T4 | Contributor | Where are languages in the catalog, and what share and profile does Rust have? |
| T5 | Engineering lead | What is OpenFGA written in? |

## Scores

Each cell lists the three auditors' scores and then the median, in bold. A round passes when the probes pass, no severity-3 or severity-4 finding is open, and no targeted median falls.

| Dimension | Baseline (A/B/C) | Round 1 (D/E/F) | Round 2 (G/H/I) | Round 3 (J/K/L) | Round 4 (M/N/O) | Round 5 (P/Q/R) | Round 6 (S/T/U) | Round 7 (V/W/X) | Round 8 (Y/Z/AA) | Round 9 (AB/AC/AD) | Median change |
|---|---|---|---|---|---|---|---|---|---|---|---|
| U1 Answer first | 1 1 1 → **1** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 4 → **3** | 1 → 3 |
| U2 Reader's language | 2 2 2 → **2** | 2 2 2 → **2** | 3 3 3 → **3** | 2 2 3 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U3 Recognition over recall | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U4 Hierarchy and scent | 2 2 2 → **2** | 2 3 3 → **3** | 3 2 2 → **2** | 2 2 3 → **2** | 2 2 3 → **2** | 3 3 2 → **3** | 3 3 2 → **3** | 2 2 3 → **2** | 3 3 2 → **3** | 3 3 3 → **3** | 2 → 3 |
| U5 Data integrity | 1 1 2 → **1** | 3 2 2 → **2** | 2 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 1 → 3 |
| U6 Consistency | 1 1 1 → **1** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 3 2 → **2** | 3 2 2 → **2** | 1 → 2 |
| U7 Wayfinding and control | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U8 Honest states | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 3 2 2 → **2** | 2 3 2 → **2** | 3 2 2 → **2** | 2 3 2 → **2** | 3 3 3 → **3** | 2 3 2 → **2** | 2 3 3 → **3** | 2 → 3 |
| U9 Accessibility | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 → 3 |
| U10 Density and responsiveness | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 3 → **2** | 3 3 2 → **3** | 3 2 3 → **3** | 3 2 2 → **2** | 2 3 2 → **2** | 2 → 2 |
| J1 Visceral | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| J2 Behavioral | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 → 2 |
| J3 Reflective | 2 3 3 → **3** | 2 3 2 → **2** | 2 3 3 → **3** | 3 3 3 → **3** | 3 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 2 → **3** | 3 3 2 → **3** | 3 3 3 → **3** | 3 → 3 |
| J4 Voice | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |

| Round | Verdict |
|---|---|
| Round 1 | **Failed.** J3 fell from 3 to 2: the language section led with debt ("No profile covers 356 files"). Six severity-3 findings were open. |
| Round 2 | Medians passed: none fell and eight rose. Seven severity-3 findings were open, four of them caused by the model. |
| Round 3 | Medians passed against the baseline. U2 and U4 dipped against round 2 but not below the baseline. Three severity-3 findings are open, all in the model. |
| Round 4 | **Failed.** J3 fell from 3 to 2: the cards said "Covered by none" beside partial counts, and the Overview hid 10 of the 22 languages without a profile behind "10 more". Five severity-3 findings were open: four on coverage wording and the hidden languages, one in the model. |
| Round 5 | **Passed.** No median is below the baseline, nine are above it, and no auditor raised a severity-3 or severity-4 finding. All three succeeded at every task. |
| Round 6 | **Passed**, on the code after the code review's fixes. No median fell; ten are above the baseline, with density rising to 3. No auditor raised a severity-3 or severity-4 finding, and all three succeeded at every task. |
| Round 7 | **Passed**, on the language page's first Linguist line. No median is below the baseline and ten are above it: honest states rose to 3 and hierarchy fell back to 2. No auditor raised a severity-3 or severity-4 finding, all three succeeded at every task, and none raised the Go page's generated and vendored counts. |
| Round 8 | **Failed.** One severity-3 finding (Y1): the repository's status and level start about 7,100px down the S4S Overview, under the language card and the inventory, with no link to them. All three auditors succeeded at every task, and no median fell below the baseline. |
| Round 9 | **Passed**, on the final code. A status line under the language card names the status and level and links the status card. No median is below the baseline, ten are above it, and hierarchy is back to 3. No auditor raised a severity-3 or severity-4 finding, and all three succeeded at every task. |

### Task outcomes

| Task | Baseline | Round 1 | Round 2 | Round 3 | Round 4 | Round 5 | Round 6 | Round 7 | Round 8 | Round 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| T1 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 |
| T2 | **Fail ×3** | Partial ×1, success with untrusted counts ×2 | Success ×3, with effort ×1 | Success ×3, with effort ×2 | Success ×2, partial ×1 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 |
| T3 | Partial ×1, success with effort ×2 | Success ×1, with effort ×2 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 |
| T4 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 |
| T5 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 |

In rounds 5 to 9, T1, T2 and T5 take no clicks from the landing view, T4 takes 1 or 2, and T3 takes 2 or 3. In round 4, the partial T2 had to rebuild 10 hidden languages from the cards.

## Metrics

These are the `metrics.json` summaries for the baseline and round 9. They match rounds 5 to 8, except for the Go page's line of Linguist's classes and the Overview's status line. No route has a serious axe node or a mobile overflow, before or after; every route has one moderate `region` finding, as on `main`.

| Route | Page height | Targets under 24px | Words above the fold |
|---|---|---|---|
| S4S overview | 11,774 → 12,203 | 1 → 1 | 346 → 375 |
| S4S catalog | 6,454 → 6,744 | 0 → 0 | 346 → 346 |
| S4S Language list | 3,767 → 4,734 | 2 → 2 | 204 → 230 |
| S4S Unit list | 4,296 → 4,482 | 0 → 0 | 203 → 202 |
| S4S language:rust | 10,649 → 13,122 | 9 → 11 | 215 → 209 |
| S4S unit seikika-languages | 1,652 → 1,606 | 1 → 1 | 231 → 247 |
| S4S crate seikika-languages | 5,641 → 5,752 | 2 → 2 | 367 → 380 |
| OpenFGA overview | 6,078 → 6,828 | 0 → 0 | 233 → 306 |
| OpenFGA catalog | 3,030 → 3,481 | 0 → 0 | 233 → 281 |
| OpenFGA Language list | new: 2,191 | 1 | 228 |
| OpenFGA language:go | new: 2,632 | 1 | 193 |

Round 3's capture showed more small targets: 16 on the Rust page, 10 on the unit page and 8 on the crate page. These were the new language badges, legend links and standard links. They now meet the 24px minimum. The Rust page's two extra are the data grid's column-resize buttons, on the relation table that the split by kind adds. The Rust page is longer because of the share bar and that split table; see [Findings left open](#findings-left-open). The Language lists grew in round 5 because each card gains a "Files left out" count.

Before round 7, the story probes ran against report-ui fixtures from before languages, which had drifted from a fresh render. Round 7's probe ran on regenerated fixtures that carry S4S's 45 languages and 102 units and OpenFGA's 16 and 2, with the two probes pinned to old counts re-pinned ([#647](https://github.com/seikika/seikika/issues/647)).

## What each round changed

| Round | Change | Finding it answers |
|---|---|---|
| 1 | Language and Unit declare `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J), so they sit under Code with the work they describe, not in the meta-catalog | Language could not be reached from the sidebar or the Overview (baseline, severity 4) |
| 1 | The Overview opens with "What is the code written in?": a share bar in Linguist colours, a note on what share counts, and the languages no profile covers, each with its file count | No ranked share of the code (severity 4); T2 failed |
| 1 | `display.sortBy` (`-share`, `-files`), with grid sorting applied to cards; Language cards show share as a percentage | JSON and Markdown outranked Rust; share was shown without % |
| 1 | A language page shows its share of bytes and of lines, each labelled, a bar with the language emphasised, its tools and its standards as links. The breadcrumb uses Linguist's name | Share 54.4 against tokei's 37.4 was unexplained; the crumb read "rust" |
| 1 | A crate or unit header shows "Written in" with swatched links, the primary language marked, and a link to its unit | T3 needed four steps and a guess |
| 1 | "N scorecards" shows only when a scorecard rates the kind | "0 scorecards" on every language |
| 2 | A reference field, such as a unit's primary language, shows the entity's name on cards, the grid, facts and field lists, with the id as the link's title | `language:javasc ript` wrapped mid-id (severity 3) |
| 2 | The connector leaves `share` out for a language none of whose bytes count, and gives small shares to a hundredth | "Share of code 0%" on Markdown with 1,880 files (severity 3) |
| 2 | Overview chips say "49 of 199 files", and cards show the uncovered count | The Overview's counts differed from the cards' (severity 3) |
| 2 | The Overview leads with "Profiles cover 99.8% of the code" | J3 fell in round 1 |
| 2 | Incoming relations split by the linking kind when two kinds share a name; the reserved Language labels `^primaryLanguage` "Mostly written in it", and validation accepts a `ref` field as the inbound side | Five unexplained counts on the Rust page (severity 3) |
| 2 | Swatches get a stronger hairline in dark mode; the Unit question reads "What is in it, and what is it written in?"; the kind breadcrumb keeps its spaces | Black dots vanished on dark; duplicate headings; "Catalog/ Code" |
| 3 | A `coverage` field, either profile, none, or left out (every file excluded, generated or vendored), and the Overview names the left-out languages | Bicep, Puppet and Open Policy Agent read "Profiled no" with 0 uncovered (severity 3) |
| 3 | The share bar folds every remaining part into "14 other languages 5.3%", and `formatShare` writes hundredths below 0.1% | The legend summed to 99.8%; Shell read 0.1% in one place and 0.05% in another (severity 3) |
| 3 | The crate header reads "Its Rust profile names …", not "Checked by", so it no longer claims that coverage ran | It contradicted "Not in scope: Rust crate line coverage" (severity 3) |
| 3 | S4S labels the crate side of `usedByCrate` "Languages, as tokei counts them" | "Used by crate: Markdown, Rust, TOML" was backwards (severity 3) |
| 3 | Language links, legend links and standard links are at least 24px | The increase in small targets in round 3's capture |
| 4 | Language swatches are rounded squares (`.sk-swatch`), so a round dot always means a level | Dots meant a level in some views and a language colour in others; Rust's colour is close to bronze (severity 3) |
| 5 | `coverage` reads `yes`, `missing` or `not needed`, and a `leftOutFiles` field counts files left out of policy: matched by an `exclude` entry, or generated or `.gitattributes`-vendored with no dialect naming them. Cards show "Profile", "Files needing a profile" and "Files left out", and the grid groups by profile | "Covered by none" beside 37 of 99 files; "left out" undefined; three words for one state (severity 3, all three round-4 auditors) |
| 5 | The Overview lists every language whose profile is missing (up to 30) and links the Language grid grouped by profile; its sentences use the cards' words | The Overview hid 10 of 22 languages, including all the code ones, behind "10 more" (severity 3) |
| 5 | The language page says in words why the profile is or is not needed, and why files are left out | "Profiled yes" and "Registered no" were unexplained |
| 5 | Tool chips keep a gap between the tool and its role | "rustfmtformatter" (severity 2) |
| 6 | The language page splits the files left out into those an `exclude` entry matches and those generated or vendored, so the parts add up; Linguist's generated and vendored counts, which also take in files the profile checks, such as `.github/` workflows, no longer explain it. The Overview's link past 30 languages reads "N more in the Language grid", since a saved grid view can change its grouping | Round 5: "13 files: 13 generated, 10 vendored" (P1, Q7, R2, severity 2), and the code review that followed: YAML would have read "23 files: 1 generated, 39 vendored, 22 excluded". Scored by round 6 |
| 7 | The language page names Linguist's classes on their own line, "Linguist marks: 13 generated, 10 vendored. A file can be in more than one, and a profile can still check it", below the files left out | Round 6: "13 files: 13 generated or vendored" above fields that say Generated 13 and Vendored 10 (all three auditors, severity 2). No round-7 auditor raised it |
| 8 | The Linguist line makes no claim about profiles: "13 generated, 10 vendored, as Linguist classes them; a file can be both. Files left out, above, are counted by policy", or "None is left out". Documentation, which only keeps a file out of share, is not listed | The code review of round 7's line: "a profile can still check it" is false for a generated file no dialect names. Scored by round 9 |
| 9 | The Overview's status line, "Status: Needs attention · Repository level bronze · Where it stands ↓", sits under the language card and moves focus to the status card | Round 8: Y1, the status 7,100px down (severity 3); Z10 and AA as severity 2 |

## Findings left open

No severity-3 or severity-4 finding is open. These severity-2 findings and below remain after round 9.

| Finding | Severity | Why it stays open |
|---|---|---|
| The Rust page lists the same crates in several relation tables, one of them headed "Languages" because it is CodeUnit's `languages` relation seen from the other side, and is about 13,000px long. S4S has both Unit (102) and Code unit (78), and both "Language" and "Reviewed language" (33, tokei's names such as "BASH"); the Language list says no scorecard rates it while the Rust page lists "Languages under AI review" | 2, all three round-5 auditors (3 for one in round 4) | S4S runs the tokei languages package (D01M92F2SKX621PH8DS7DBGBWTM) beside the core's units. That package owns CodeUnit and S4S's `usedBy*` relations. Retiring them in favour of the core's Unit is a change to the package and to S4S's tests, with its own decision. A label for the heading cannot wait for it: the core's Language cannot name a package's relation, and a kind extension cannot label relations. OpenFGA, which has only the core kinds, has no duplication: its Go page is 2,581px. |
| The npm workspace root `seikika-ui-workspace` and the cargo root both own every file, so `seikika-ux` appears twice, and the npm root's primary language is Rust | 2 | Whether a workspace root that is only a list of members is a unit is a model question for D01M9CRSW2S96VQCG91H9CDSGZN. The unit carries `workspaceRoot: true`, so a later page can fold such units. |
| The Rust page shows a second share (37.4% of lines) that the Overview does not, and does not say whether Rust is also the largest by lines | 2 | Both are labelled on the language page. The Overview keeps one measure, GitHub's. |
| Cards show "—" for share without saying why, and "left out" does not always match it: CEL has all 12 files left out but a 0.01% share, and Svelte has none left out but no share. "Profiles cover 99.8% of the code" counts bytes, beside a count of files | 2 | Two rules meet here. Share follows Linguist, which drops generated, vendored and documentation files; "left out" follows policy status: an `exclude` entry matches the file, or it is generated or `.gitattributes`-vendored with no dialect naming it. The language page says which applies ("Not counted: …"); the card has no room. Naming the two apart is the next step. |
| On the Language list, a missing profile looks like one that is there: the same badge, and the grid does not put missing first | 2 (V3, X F7) | The grid groups by profile; giving `missing` a warning tone needs a tone per enum value in the kind's display, which the schema has not got. |
| Counts from tokei and from Linguist disagree between views: the sidebar's "Go file 286" and the Go page's 493 files; a crate "Written in" four languages and three "as tokei counts them" | 2 (X F1, F3) | Same cause as the duplicated Rust tables: S4S and the OpenFGA example still run the tokei package beside the core's Language. |
| Python and TypeScript, and Vue and Shell, are close in the share bar's Linguist colours | 2 | The colours are GitHub's, so readers recognise them; every segment has a labelled legend entry. |
| The status card itself still sits under the inventory, about 7,100px down the S4S Overview | 2 | The status line above the inventory names it and links to it (round 9). Moving the card is a change to the Overview's breadth-first order, which is the same on `main`. |
| Mobile tabs clip at "C…"; the "Code" crumb is not a link; "Cards show the grid's first visible fields…" reads as robotic | 1 | Unrelated to languages; the same on `main`. |

## Joy

| Opportunity | Taken? |
|---|---|
| A language bar like GitHub's on the landing view | Taken. Every round-2 and round-3 auditor named it as the Overview's identity. |
| Lead with coverage, then the gap ("Profiles cover 99.8%…") | Taken in round 2. J3 returned to 3. |
| One language chip everywhere: swatch, name, link | Taken for headers, units, chips and reference fields |
| A toolchain strip with live per-crate status (rustfmt ✓, clippy ? …) | Declined for now. It needs each tool's result per unit, which the profile does not record. |
| A "Code in Rust" table, one row per crate | Waits on retiring S4S's CodeUnit (above) |
| A profile meter that names the next win ("Next: profile Diff, 97 files") | Not yet. Round 5's auditors ranked it first; the Overview already lists the missing languages by file count, largest first. |
