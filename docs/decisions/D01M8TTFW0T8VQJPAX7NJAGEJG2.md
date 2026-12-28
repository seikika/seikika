---
id: D01M8TTFW0T8VQJPAX7NJAGEJG2
decided: 2026-12-02T07:45:00Z
---

# Catalog property filters use a cascade select

## Decision Outcome

The catalog grid's property filter is a path: a property, then one value. That control is the Zag.js cascade select (`@zag-js/cascade-select` 1.49.0) with Seikika markup. `@seikika/ui` owns the component and the dependency. `@seikika/design` keeps the token documents. The component tokens alias `color.card`, `color.fg`, `color.muted`, `color.line`, `color.accent-bg`, `color.accent`, and `color.danger`. The public package cannot depend on the private design package (D01M8TSPPNHCGC2KGWJQXKP2KKC), so the machine does not live in `@seikika/design`.

## Decision Drivers

A short flat list stays a native select. Kind, scope, grouping, and relationship direction are flat. Search stays a text field. Applied property filters stay chips. Choosing a value adds one filter for that property and clears the control. The property leaves the list while its chip is present. Filters still apply before grouping.

## More Information

This is the first Zag machine. [The token decision](./D01M8TRQXY3Z6QWG3SY26BZPKKE.md) reserved Zag for a dialog, menu, or listbox and did not add the dependency, because the UI had none of those widgets yet.

See [relational exploration](../design/relational-exploration.md) and [frontend architecture](../design/frontend.md).
