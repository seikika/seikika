---
id: D01MAT7Y5M6MQYNVJY82821M1WH
decided: 2026-12-26T22:00:00Z
---

# Action forms take conditions, sections, labels and entity suggestions

## Context and Problem Statement

Backstage templates use `dependencies` with `oneOf`, `enumNames`, pages of fields, entity
pickers and multi-line text. D58 allowed none of these, so an importer had to drop them or refuse the
template.

## Considered Options

`oneOf` with a discriminator is what Backstage writes. It reports a wrong value as a
mismatch with every branch, and a form has to guess which branch the reader means. An expression language in
the schema (`x-seikika-visible-if` with CEL) would need a second evaluator in the browser, and other JSON
Schema tools would ignore it. An operator UI bundle for each converted template already works, at the price
of code for every form.

## Decision Outcome

**An action's inputs can say that a field applies only under a condition, group fields into sections, label
choices and suggest entities, so a form converted from a Backstage software template keeps working.** This
widens the form-renderable subset of D58. The contract is in
[minimal-ui.md §4](../design/minimal-ui.md#4-generated-action-forms-d58).

| Question | Answer |
|---|---|
| How is a condition written? | `allOf: [{if, then, else?}]` on `inputs`, in standard JSON Schema. Validators and MCP clients that know JSON Schema understand it |
| What can `if` test? | Inputs against constants, combined with `allOf`, `anyOf` and `not`. A browser can decide that while somebody types |
| What about a hidden field? | It is not sent. The server refuses an input whose condition does not hold and says when it applies |
| Who fills in defaults? | The server, from the branches that hold, until nothing changes. The form decides with the same defaults |
| What does Seikika add to JSON Schema? | `enumNames` as Backstage writes it, and `x-seikika-sections`, `x-seikika-entities`, `x-seikika-placeholder` and `x-seikika-widget: textarea` |
| Does the server check a suggested entity? | No. An error would reveal entities the requester may not see |

## Confirmation

The Rust validator and the reference portal's Python oracle agree on 18 more refusals
(`check:parity`). Tests cover defaults that lead to other conditions, refusal messages, federated children,
MCP, the browser's evaluation, and a story that hides a field and brings its value back.

Reopen when a converted template needs a condition the subset cannot write, when the browser and the
server disagree about which fields apply, or when a mistyped entity id becomes a common cause of failed runs.
