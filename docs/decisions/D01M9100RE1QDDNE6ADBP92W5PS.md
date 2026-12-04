---
id: D01M9100RE1QDDNE6ADBP92W5PS
decided: 2026-12-04T17:00:51Z
---

# Fixture repositories keep their own YAML style

**The yamark check (D97) skips the files of fixture repositories that stand in for another
organization's projects:** `examples/frontend-lint-fleet/fleet/` and
`packages/frontend-lint/tests/fleet/`. Every other tracked `.yaml` and `.yml` is still checked.

**Why.** Those files are inputs that lint-inventory reads, not configuration Seikika maintains.
Real teams write GitLab CI, lefthook and pre-commit files in block style, and the example must
show what the tool sees in them. Yamark's compact style would rewrite `script:` lists as flow
sequences. That would change the evidence's line numbers, and it would hide that lint-inventory
reads CI files line by line, not as YAML documents. That limit is recorded in
[frontend-lint-fleet.md](../design/frontend-lint-fleet.md).

| Alternative | Why not |
|---|---|
| Format the fixtures | No longer what teams write; evidence and the live acceptance seed change with it |
| A `# yamark: ignore` marker per file | Yamark 0.6.1 has none |

Amends D97's scope ([D01M7XJYYDR0000000000000000](D01M7XJYYDR0000000000000000.md)) by two
paths. CI and `scripts/check-generated.sh` list them beside the D98 exclusion.
