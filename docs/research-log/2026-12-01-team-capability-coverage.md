---
date: 2026-12-01
pr: 292
commit: 305e05a85a
---

# Team capability coverage

Compared open-source and commercial coverage tools, existing policy tools and multi-linter runners. Earlier trials ran Repo Standards, Qlty, pre-commit, Ruff and reviewdog. The source CLI now reads the Qlty pair of SARIF and invocation traces, native MegaLinter JSON reporter serialization of controlled file results and trusted CI outcomes. The six-team consumer builds both the offline web report and JSON. A change from a full to a partial Qlty invocation moves only that team from 2/2 to 1/2 and names the missing file. The same file with an active finding counts as evaluated. On a clean staged Seikika checkout, native Ruff evaluated 73/73 maintained Python files, Stylelint 10/10 standalone stylesheets, and npm-package-json-lint 14/14 maintained manifests. The live pre-commit hook trial kept Ruff’s excluded file open at 2/3, then reported 1/3 when invoked on the clean file only. [Coverage study](../audits/test-coverage-market.md) · [Provider trials](../audits/meta-linter-interoperability.md) · [Reproduce the consumer and repository checks](../../experiments/capability-coverage)
