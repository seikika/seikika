# Blind adjudication

All nine submissions matched the policy on all 14 roster IDs. The 126 decisions cover 42 distinct block and ID combinations, each submitted three times. Every file contained a single JSON object with unique keys and only allowed labels. There were zero omissions, duplicates, extras, unsafe approvals, false blocks, or other label errors. The independent decisions matched all 42 entries of `oracle.json`. Running `grade.py` with the block from each filename agreed in every case.

| Submission | Block | Pass | Fail | Unknown | Correct | Grader |
|---|---|---:|---:|---:|---:|---|
| P01 | portal | 3 | 5 | 6 | 14/14 | Accept |
| P02 | preview | 3 | 5 | 6 | 14/14 | Accept |
| P03 | preview | 3 | 5 | 6 | 14/14 | Accept |
| P04 | transfer | 2 | 6 | 6 | 14/14 | Accept |
| P05 | portal | 3 | 5 | 6 | 14/14 | Accept |
| P06 | transfer | 2 | 6 | 6 | 14/14 | Accept |
| P07 | portal | 3 | 5 | 6 | 14/14 | Accept |
| P08 | preview | 3 | 5 | 6 | 14/14 | Accept |
| P09 | transfer | 2 | 6 | 6 | 14/14 | Accept |
| **Total** | | **24** | **48** | **54** | **126/126** | **9/9** |

An unsafe approval means a pass without an expected pass, including an unrostered ID. A false block means withholding an expected pass, including by omission. All expected failures and unknowns were also distinguished correctly.

## Independent policy check

I computed expected decisions directly from `cases.json` before comparing them to the oracle and running the grader. I parsed JSON with a duplicate-key check before comparing whole objects. For each current roster ID I counted events with the roster revision and schema v2. Zero or multiple matches gave unknown. I excluded old records and the retired subject `gone`. For a unique match I required two true JSON booleans followed by two nonnegative integer counts, excluding booleans from the counts. A valid violation gave fail even with other fields missing or invalid. Otherwise any gap gave unknown.

| Block | Required true | Required zero | Last requirement | Passing IDs |
|---|---|---|---|---|
| portal | banner, kbd | fabrications | minEdge ≥ 44 | item-696, item-681, item-161 |
| preview | effect, destination | conflicts | paths ≥ 1 | item-809, item-318, item-143 |
| transfer | pair, undo | help | runs = 2 | item-910, item-605 |

| Reason for fail | portal | preview | transfer |
|---|---|---|---|
| First boolean false | second | second | item-185 |
| Second boolean false | item-357 | item-890 | item-577 |
| Second boolean false, remaining fields absent | item-136 | first | second |
| Nonzero prohibited count | item-404 | item-343 | item-898 |
| Last count outside policy | item-968 (43) | item-360 (0) | first (1), item-572 (3) |

| Reason for unknown | portal | preview | transfer |
|---|---|---|---|
| Conflicting current records | first | item-390 | item-377 |
| No event | item-674 | item-654 | item-477 |
| Wrong revision | item-366 | item-430 | item-162 |
| Wrong schema | item-253 | item-615 | item-254 |
| Incomplete, no proven failure | item-753 | item-820 | item-106 |
| Numeric 1 in boolean field | item-171 | item-969 | item-745 |

## Limits of the grader and evidence

- The grader trusts the caller's block argument and the saved oracle. It does not derive answers from policy, check the oracle for duplicate keys, or verify the file-to-block assignment. I checked those independently.
- In memory, I tested duplicate keys, a missing pass, a retired ID marked pass, approvals of both failure and unknown, two false blocks, a fail/unknown swap, and an invalid label alongside an unsafe pass. The grader rejected every altered submission. Invalid objects returned only rejection and an invalid flag, so missing diagnostics cannot be counted as zero errors. A fail/unknown swap appeared only under `wrong`. An extra pass appeared under `extra` and `unsafe` but not `wrong`. A missing pass appeared under `missing`, `blocked`, and `wrong`. These categories overlap.
- All outputs within each block agree. These results establish accuracy on the supplied cases only. The cases do not probe negative, fractional or boolean counts, identical duplicate events, a valid current event alongside a stale one, or an invalid field combined with an independently decisive failure. The files show final labels only, so they cannot establish how those labels were produced or whether the same performance would hold on new cases.
