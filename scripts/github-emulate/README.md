# GitHub connector integration fixture

These maintainer tests run the GitHub connector against Emulate, which serves
a local GitHub API fixture. The tests check the records the connector emits
without requiring a GitHub token.

The [connector integration job](../../.github/workflows/ci.yml) builds the
connector, installs the locked fixture dependencies with Node 24, and runs
`connector.test.mjs`. See the [test file](connector.test.mjs) for the requests
and expected records.

Each request passes through [contract.mjs](contract.mjs), which fails the test if GitHub's published
API description has no such call, parameter or body field. The same description supplies the answers
of one test. [github-openapi.json](github-openapi.json) is the part of it that the connector uses,
from the MIT-licensed `@octokit/openapi`. To update it, run the commands at the top of
[vendor-openapi.mjs](vendor-openapi.mjs).
