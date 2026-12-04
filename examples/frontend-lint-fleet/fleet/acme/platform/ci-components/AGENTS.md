# CI components

Shared GitLab CI/CD components owned by the front-end platform team. `templates/eslint` is the
ESLint job every front-end project should include. Keep its artifact contract stable:
`eslint-report.json` is ESLint's built-in JSON output, read by the organization's lint report.
