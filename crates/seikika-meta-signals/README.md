# seikika-meta-signals

[Measure the coverage of a portal’s own rules](https://seikika.com/packages/meta-scoring/).

Prints the signals the [meta-scoring package](../../packages/meta-scoring/README.md) reads about a
portal's own standards, as newline-delimited JSON records. It is a tool, not part of the box
([Seikika and tools](../../docs/design/seikika-and-tools.md)): Seikika describes what a portal is,
and this tool holds one package's opinions about how well it is made.

It works outside Seikika. Run it by hand on any portal directory or manifest file and it prints the
same lines Seikika's runner reads:

```sh
cargo run -q -p seikika-meta-signals -- .seikika
seikika-meta-signals examples/github-org-federation/public.yaml --results results.json
```

| Record | Signals |
|---|---|
| `scorecard` | `reviewRubricHash`: the hash of the rubric that reviews scorecards |
| `rubric` | `alwaysPass`, `notOneQuestion`, `deterministicCandidates`, `determinismHints`, `reviewRubricHash` |
| `portal` | `gatedBy`, `deferredToJudgement`, `deterministicCandidates`, `metaLevels`, `atNone`, `reviewRubricHash` |

Each record's `externalId` is the id Seikika gives the same node, such as
`rubric:seikika/crate-design`, so the package maps the signals onto the core's own entities. The
tool also describes the portals listed in `portal.describes`. Without `--results`, it reads the
portal's `results.json` when the portal is a directory that keeps one; the committed levels in
`metaLevels` and `atNone` come from that file.

The package runs it through `builtin:runner`, which finds `seikika-*` tools next to its own
binary. Its `portal` parameter is the portal's path from the directory Seikika runs in.

- [Reserved kinds and the meta-scoring split](../../docs/design/reserved-kinds.md)
- [Tests, including one that runs the binary](tests/cli.rs)
