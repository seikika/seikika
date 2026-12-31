---
date: 2026-12-29
---

# A service lists whoever uses its APIs

**Result: in a made-up company of 33 components, the Payments service now lists all five users of its API. Before, its page listed two, both linked by `dependsOn`.**

Three people played by fresh agents judged that portal earlier the same day. One could not answer what depends on the service, because its page and its map left out whoever uses its API. The map also read an incoming arrow from the wrong end: "Order placement, Used directly by, Payments service".

| Question | Before | After |
|---|---|---|
| Who uses the Payments service, on its page | 2 | 2 directly and 5 through its API, two of them in both lists |
| The arrow from Order placement | "Used directly by" | "Depends on" |
| Entities on the home page | 211, with 83 fields and other parts of the portal's model | 110, as in the catalog |
| Search for "create a new service" | Five documents, no form | The form comes first |

## Why the page works it out

`apiSuppliers`, a computed field of the `backstage` package, already follows these relations. Only administrators may read it, because a computed list is the same for every reader and can name a hidden component. `display.through` follows the relations that each reader was given instead. A test in `crates/seikika-api/tests/restricted_catalog.rs` hides a component that uses an API: its owner sees it on the list, and somebody else does not.

## An open page and a changed file

A reader of 0.20.0 changed a catalog file and still saw the old text on an open page after 90 seconds. On this commit the page offers "Newer data" and shows the new text without a reload. `scripts/docs-acceptance.sh` now does this in a browser, with a real server and connector.

## Limits

- One portal with invented data, seen as one reader on a desktop and a phone. No fresh evaluator has judged the change.
- The totals of scorecards are still wrong for a reader who may not see other teams' details. That is separate work.
- A list follows at most three relations. The words on an arrow come from the kind it starts at, so a kind without `display.relations` shows the field's name in words.
