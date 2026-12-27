---
id: D01M8VJY642P77N0NA8YQFRPZVC
decided: 2026-12-02T14:40:00Z
---

# Standards and meta-standards use different marks

## Decision Outcome

A portal and a report show a standard and a meta-standard with different words, icons, and sentences. They use the color tokens already shipped. Medal color stays the level. This decision does not add a hue.

A standard rates catalog work. Its mark says Standard, draws a ladder, and sits on the card surface with one line. The sentence says the level is about that work.

A meta-standard rates a standard, or the model that standard reads: a rule, scorecard, kind, field, connector, rubric, or assessment. Its mark says Meta-standard, draws the ladder inside a frame, and sits on the tint with a double line. The sentence says gold means well-formed, not that the work passed. That follows [meta gold is not good](./D01M831P5QWJQ4A2FT85N5MXJQF.md).

A comparison is neither. The mark is `RoleMark` in `@seikika/ui`. Report pages and the portal grid compose it. They do not invent a second chip.

## More Information

See [report UX](../design/report-ux.md) and [the frontend kit](../design/frontend.md).
