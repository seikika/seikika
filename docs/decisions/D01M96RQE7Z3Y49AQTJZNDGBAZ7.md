---
id: D01M96RQE7Z3Y49AQTJZNDGBAZ7
decided: 2026-12-06T23:00:00Z
---

# A map rule can name every entry of a connector, and read policy

## Decision Outcome

**A map rule's `from: '*/<record kind>'` is one rule per connector entry whose `records` list
that kind, and `connector:*` in a kind's `identityFrom` and `sources` is those entries' labels in
the order the connectors are declared. Map rules may read `policy`.** So a package maps a
connector it can't name the entries of, and the operator sets precedence by the order they
declare them. Design: [backstage-compatibility.md](../design/backstage-compatibility.md) §4.4.

1. **Expansion, not a new merge.** The manifest is rewritten when it is read, in each kind and
   each kind extension before extensions are folded: derive, validate, explain and the report
   see ordinary rules and labels, and a kind's `connector:*` means the entries its own rules
   match. Each expanded rule keeps its entry's own source label, so one deployment's outage,
   freshness and claims stay its own. A wildcard rule's error is reported once, and a kind's
   own rules are reported where they were written. `source: connector:*` is allowed only on a
   wildcard rule. A `*/portal` rule does not stop federation discovery feeding `Portal` from
   each entry: a connector whose `portal` records only add signals is named in its own rule.
2. **Declaration order is precedence.** A label named beside `connector:*` keeps its place and is
   not repeated, so `[connector:acme, connector:*]` puts Acme first whatever the order.
3. **A wildcard that matches nothing is an error.** Validate names the record kind no connector
   declares, instead of the kind silently having no source.
4. **`policy` is readable in `id`, `set` and `relations`.** Tables an operator edits, such as
   aliases between deployments, stay out of the package's rules.

## Confirmation

Measured on the three Backstage deployments of experiments/backstage-compat: the portal there
needed three copies of each of five rules, held together with YAML anchors, and an alias table
inlined as a CEL literal (friction #431, #432).

## Considered Options

Rejected:

- **`from` as a list of entries.** The package still has to know the entries' names.
- **A pattern on the connector's package** (`from: builtin:backstage/…`). Packages are also paths
  and release specs, and the record kind already names what is read.
- **Precedence by a new field.** The order connectors are declared is already in the manifest and
  in review; a second ordering could disagree with it.
