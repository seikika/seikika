# Language in the report

Language and Unit became core kinds in D01M9CRSW2S96VQCG91H9CDSGZN, but the report showed them as meta-catalog entries with raw ids. This pass makes what the code is written in a first-class answer in the report: the share of each language on the Overview, Language and Unit beside the code they describe, and a crate's languages and tools on its own page. The procedure is [design-audit](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/SKILL.md), and the rubric is [references/rubric.md](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md). Each round's panel was three fresh auditors who saw only the screenshots, `metrics.json`, the tasks and the rubric. The implementer scored nothing.

**Result.** Rounds 5, 6, 7, 9, 12 and 13 passed, round 13 on the final code: every auditor succeeded at all five tasks, no median is below the baseline, and no auditor raised a severity-3 or severity-4 finding. In the baseline, the task asking which languages no profile covers failed for all three auditors, and the other four were partial. Eleven medians rose: answer first went from 1 to 3, data integrity from 1 to 3, and hierarchy, honest states and density from 2 to 3. The story probes pass on regenerated fixtures, and no route has a serious axe node. Rounds 1, 4, 8, 10 and 11 failed and were fixed: round 8 on the repository's status, buried under the inventory, and rounds 10 and 11 on language levels that disagreed between views, once the CodeUnit and ReviewLanguage retirement (D01M9G7X9HH856F7EC2M41ZZ1SE) put Open Code Review's scorecard on the core's Language. The severity-2 findings that remain are in [Findings left open](#findings-left-open).

## Scope

| Item | Value |
|---|---|
| Surface | The offline report (`seikika report -o web`) |
| Base | `ce995a5` on `main` |
| Portals | Seikika for Seikika (S4S, 45 languages, 102 units) and the OpenFGA example (16 languages, 2 units), which gains a `languages:` section here |
| Routes | S4S: `#overview`, `#catalog`, `#catalog/Language`, `#catalog/Unit`, `#entity/language:rust`, `#entity/unit:cargo/crates/seikika-languages`, `#entity/crate:seikika-languages`. OpenFGA: `#overview`, `#catalog`, plus `#catalog/Language` and `#entity/language:go` after the change |
| Viewports | 1280×800 and 390×844, light and dark, plus a full desktop page |
| Probes | `pnpm storybook:probe` before each panel and on the final code: 190 stories × 4 views (760) through round 3, 193 × 4 (772) from round 4, 195 × 4 (780) from round 11 |

| Task | Reader | Question |
|---|---|---|
| T1 | Engineering lead | What is the repository written in, and which language has the largest share? |
| T2 | Platform owner | Which languages have files that no profile covers, and how many files? |
| T3 | Crate owner | What is `seikika-languages` written in, and which tools check it? |
| T4 | Contributor | Where are languages in the catalog, and what share and profile does Rust have? |
| T5 | Engineering lead | What is OpenFGA written in? |

## Scores

Each cell lists the three auditors' scores and then the median, in bold. A round passes when the probes pass, no severity-3 or severity-4 finding is open, and no targeted median falls.

| Dimension | Baseline (A/B/C) | Round 1 (D/E/F) | Round 2 (G/H/I) | Round 3 (J/K/L) | Round 4 (M/N/O) | Round 5 (P/Q/R) | Round 6 (S/T/U) | Round 7 (V/W/X) | Round 8 (Y/Z/AA) | Round 9 (AB/AC/AD) | Round 10 (AE/AF/AG) | Round 11 (AH/AI/AJ) | Round 12 (AK/AL/AM) | Round 13 (AN/AO/AP) | Median change |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| U1 Answer first | 1 1 1 → **1** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 4 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 4 → **3** | 1 → 3 |
| U2 Reader's language | 2 2 2 → **2** | 2 2 2 → **2** | 3 3 3 → **3** | 2 2 3 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U3 Recognition over recall | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 2 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U4 Hierarchy and scent | 2 2 2 → **2** | 2 3 3 → **3** | 3 2 2 → **2** | 2 2 3 → **2** | 2 2 3 → **2** | 3 3 2 → **3** | 3 3 2 → **3** | 2 2 3 → **2** | 3 3 2 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 2 3 → **3** | 2 → 3 |
| U5 Data integrity | 1 1 2 → **1** | 3 2 2 → **2** | 2 3 3 → **3** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 3 3 → **3** | 3 3 2 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 1 → 3 |
| U6 Consistency | 1 1 1 → **1** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 3 2 → **2** | 3 2 2 → **2** | 2 2 3 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 3 2 → **2** | 1 → 2 |
| U7 Wayfinding and control | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U8 Honest states | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 3 2 2 → **2** | 2 3 2 → **2** | 3 2 2 → **2** | 2 3 2 → **2** | 3 3 3 → **3** | 2 3 2 → **2** | 2 3 3 → **3** | 3 2 2 → **2** | 3 2 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| U9 Accessibility | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 → 3 |
| U10 Density and responsiveness | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 3 → **2** | 3 3 2 → **3** | 3 2 3 → **3** | 3 2 2 → **2** | 2 3 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| J1 Visceral | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |
| J2 Behavioral | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 2 2 → **2** | 2 → 2 |
| J3 Reflective | 2 3 3 → **3** | 2 3 2 → **2** | 2 3 3 → **3** | 3 3 3 → **3** | 3 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 2 → **3** | 3 3 2 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 → 3 |
| J4 Voice | 2 2 2 → **2** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 3 3 3 → **3** | 2 → 3 |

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
| Round 9 | **Passed.** A status line under the language card names the status and level and links the status card. No median is below the baseline, ten are above it, and hierarchy is back to 3. No auditor raised a severity-3 or severity-4 finding, and all three succeeded at every task. |
| Round 10 | **Failed**, on the code after D01M9G7X9HH856F7EC2M41ZZ1SE retired CodeUnit and ReviewLanguage. One severity-3 finding (AE F1): the Language list read "11 bronze · 14 gold". The meta-standard on the language profile made Rust bronze, and Open Code Review's own levels all counted as gold, so SQL and Svelte, with no profile, outranked Rust. All three auditors succeeded at every task; the Rust page fell from 13,122 to 9,073px. |
| Round 11 | **Failed.** The list was fixed, but two auditors raised the same severity-3 finding (AI, AJ F1; AH at 2): the Overview's Language card read "16 bronze · 9 silver", the list "10 bronze · 9 silver · 5 gold", and Rust's page and roster dot bronze. The fix reached one view, not the summary the others read. |
| Round 12 | **Passed.** Every view counts an entity's level from the scorecards on its own side. No median is below the baseline, eleven are above it, and no auditor raised a severity-3 or severity-4 finding. All three succeeded at every task. The commit review then found what no auditor raised: the list's new set-aside note had captured the level bar's `v-else`, so every other kind with levels, Unit among them, also said "No scorecard rates this kind." It also found that a meta-standard's chip could take the standard's level words. |
| Round 13 | **Passed**, on the final code, after both fixes. No median is below the baseline, eleven are above it, and no auditor raised a severity-3 or severity-4 finding. All three succeeded at every task. |

### Task outcomes

| Task | Baseline | Round 1 | Round 2 | Round 3 | Round 4 | Round 5 | Round 6 | Round 7 | Round 8 | Round 9 | Rounds 10–13 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| T1 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×12 |
| T2 | **Fail ×3** | Partial ×1, success with untrusted counts ×2 | Success ×3, with effort ×1 | Success ×3, with effort ×2 | Success ×2, partial ×1 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×12 |
| T3 | Partial ×1, success with effort ×2 | Success ×1, with effort ×2 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×12 |
| T4 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×12 |
| T5 | Partial ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×3 | Success ×12 |

In rounds 5 to 13, T1, T2 and T5 take no clicks from the landing view, T4 takes 1 or 2, and T3 takes 2 or 3. In round 4, the partial T2 had to rebuild 10 hidden languages from the cards.

## Metrics

These are the `metrics.json` summaries for the baseline and round 13, the final code; round 12's are the same. No route has a serious axe node or a mobile overflow, before or after; every route has one moderate `region` finding, as on `main`.

| Route | Page height | Targets under 24px | Words above the fold |
|---|---|---|---|
| S4S overview | 11,774 → 12,063 | 1 → 1 | 346 → 367 |
| S4S catalog | 6,454 → 6,648 | 0 → 0 | 346 → 361 |
| S4S Language list | 3,767 → 5,244 | 2 → 6 | 204 → 295 |
| S4S Unit list | 4,296 → 4,505 | 0 → 0 | 203 → 201 |
| S4S language:rust | 10,649 → 9,511 | 9 → 5 | 215 → 310 |
| S4S unit seikika-languages | 1,652 → 1,776 | 1 → 1 | 231 → 246 |
| S4S crate seikika-languages | 5,641 → 5,695 | 2 → 2 | 367 → 381 |
| OpenFGA overview | 6,078 → 6,828 | 0 → 0 | 233 → 290 |
| OpenFGA catalog | 3,030 → 3,481 | 0 → 0 | 233 → 281 |
| OpenFGA Language list | new: 2,191 | 1 | 228 |
| OpenFGA language:go | new: 2,883 | 1 | 193 |

Round 3's capture showed more small targets: 16 on the Rust page, 10 on the unit page and 8 on the crate page. These were the new language badges, legend links and standard links. They now meet the 24px minimum. The Rust page reached 13,122px in round 9, with CodeUnit's and ReviewLanguage's relation tables beside the core's; retiring them (D01M9G7X9HH856F7EC2M41ZZ1SE) brought it to 9,073px in round 10, and the extensions' longer labels to 9,511px. The Language list grew in round 5 because each card gains a "Files left out" count, and from round 10 because Open Code Review's scorecard rates the core's Language, so each card carries its level pill; its four extra small targets are the data grid's column-resize buttons.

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
| 10 | D01M9G7X9HH856F7EC2M41ZZ1SE retires CodeUnit and ReviewLanguage: tokei's line counts land on the core's Unit under `tokei`, and Open Code Review's coverage on the core's Language under `ocr`, so each project and each language shows once. S4S and the packages' tests migrate; the OpenFGA example has only core kinds and needs no change | Rounds 5–9: the Rust page's duplicate tables, "Code unit" beside Unit, "Reviewed language" beside Language, and tokei's counts disagreeing with Linguist's (severity 2) |
| 11 | A scorecard's own level names rank by their height, as their colours already did, so "checklisted" counts as silver, not gold. Reports carry each extension's `display` under the kind's `namespaces`, so `ocr.reviewedFiles` reads "Reviewed by Open Code Review: Reviewed files". An inbound relation the page does not name reads as the linking kind words it, with its title ("Language · Reviewed file"), after the relations the page names. The Language list leaves out the meta-standard's level | Round 10: AE F1, "11 bronze · 14 gold" (severity 3); "Ocr language" and "Ocr …" field labels; the Rust page opening on 443 file ids (severity 2) |
| 12 | One rule for levels, in the summary every view reads: an entity's level counts only the scorecards on its own side. The Language list says which scorecard it sets aside, and Rust's page marks that chip "Meta-standard" and lists it last | Round 11: AI and AJ F1, three level counts for one kind (severity 3) |
| 13 | The set-aside note sits after the level bar's `v-if` chain, and a level read from the other side's scorecard keeps its own words. A probe contract checks that a levelled list never says nothing rates it, and that Rust's meta-standard chip reads Bronze; a unit test covers `ownLevel` | The commit review of round 12 (high and medium) |

## Findings left open

No severity-3 or severity-4 finding is open. These severity-2 findings and below remain after round 13.

| Finding | Severity | Why it stays open |
|---|---|---|
| Levels read in two vocabularies: the Language cards carry Open Code Review's "standardized", "checklisted" and "reviewed", while the bar's legend says bronze, silver and gold | 2 (AM-2; AH, AI, AJ in round 11) | Two standards rate Language, Maintained language checks (bronze) and Open Code Review's own three levels, so the kind's bar compares them on the shared ladder. The colours match by height (round 11). Naming each scorecard's own words in the legend needs a legend per scorecard. |
| Rust is "Not in scope" of Maintained language checks, and the crate of rust-coverage, with no reason on the page; "Languages under AI review" sits under "Checked by tools" | 2 (AK-3, AK-4, AK-5, AL-8, AM-4) | Each is the scorecard's `appliesTo` in S4S, shown by "Show the scope rule" on the list but not on the entity's page. Grouping AI review apart from tools is a change to the standings block's grouping, not to languages. |
| Rust has 444 files and 443 reviewed-file links; three root units claim 6,260 files each | 2 (AH-5, AL-5, AK-7, AM-5) | Linguist resolves every tracked file; Open Code Review's records are tokei's, which skips one file Linguist counts. The root units are the workspace-root question in the next row. |
| "Profiles cover 99.8% of the code" leads, beside 351 files without a profile | 2 (AM-1) | The figure counts programming and markup bytes, as share does; the files that need a profile follow it directly, by count. Saying "of the bytes" in the headline is the next step. |
| The npm workspace root `seikika-ui-workspace` and the cargo root both own every file, so `seikika-ux` appears twice, and the npm root's primary language is Rust | 2 | Whether a workspace root that is only a list of members is a unit is a model question for D01M9CRSW2S96VQCG91H9CDSGZN. The unit carries `workspaceRoot: true`, so a later page can fold such units. |
| The Rust page shows a second share (37.4% of lines) that the Overview does not, and does not say whether Rust is also the largest by lines | 2 | Both are labelled on the language page. The Overview keeps one measure, GitHub's. |
| Cards show "—" for share without saying why, and "left out" does not always match it: CEL has all 12 files left out but a 0.01% share, and Svelte has none left out but no share. "Profiles cover 99.8% of the code" counts bytes, beside a count of files | 2 | Two rules meet here. Share follows Linguist, which drops generated, vendored and documentation files; "left out" follows policy status: an `exclude` entry matches the file, or it is generated or `.gitattributes`-vendored with no dialect naming it. The language page says which applies ("Not counted: …"); the card has no room. Naming the two apart is the next step. |
| On the Language list, a missing profile looks like one that is there: the same badge, and the grid does not put missing first | 2 (V3, X F7) | The grid groups by profile; giving `missing` a warning tone needs a tone per enum value in the kind's display, which the schema has not got. |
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
| A "Code in Rust" table, one row per crate | Possible now that tokei's counts are on the core's Unit (round 10); not yet built |
| A profile meter that names the next win ("Next: profile Diff, 97 files") | Not yet. Round 5's auditors ranked it first; the Overview already lists the missing languages by file count, largest first. |
