# A payments service and web application in one repository

Both teams call their project `app`. One writes the payments runtime in Rust. The other builds the web application in TypeScript. They share a repository and a [file-size package](../../packages/file-size/README.md), but each team chooses its own file patterns and line limits.

Run the report from the root to see both apps together. You’ll find the Rust app under the payments portal.

Run from the Seikika checkout with the CLI and workspace connector installed.

```sh
seikika validate examples/nested-monorepo/.seikika --tree
seikika report examples/nested-monorepo/.seikika --tree -o web --out /tmp/monorepo-report
seikika report examples/nested-monorepo/.seikika --tree --fixtures --out /tmp/monorepo-replay.json
```

The three-line Rust file passes the five-line limit in `payments/runtime`. The three-line TypeScript file fails the two-line limit in `web`. Open the generated index.html to inspect both results. The grouping portal declares only its immediate child. The fixture replay also includes five GitLab inventory records. Follow `project:71` to its owning namespace and then its three parent groups. The live local build reads the two source files directly.

Only the Rust runtime adopts [meta-scoring](../../packages/meta-scoring/README.md).
Its two test assertions pin passing and failing outcomes for its own size rule.
The live report evaluates that rule's definition and fixture coverage at
`payments/runtime`. The web team can use the same file-size package without
adopting the payments team's review policy.

See the [component portal design](../../docs/design/component-portals.md) for how to choose a boundary and publish the resulting snapshot to another portal.
