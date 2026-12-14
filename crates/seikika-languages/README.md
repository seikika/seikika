# seikika-languages

[Map a source file to its language and unit](https://seikika.com/operators/languages/).

Part of the box: it answers what a file is, what owns it and what checks it, from GitHub
Linguist's rules and the portal's `languages:` section alone. No connector runs, so one path
resolves in milliseconds, even a path that doesn't exist yet. The design is
[file-resolution.md](../../docs/design/file-resolution.md)
([D01M9CRSW2S96VQCG91H9CDSGZN](../../docs/decisions/D01M9CRSW2S96VQCG91H9CDSGZN.md)).

| Module | Does |
| --- | --- |
| `classify` | A path's language, in Linguist's order: `.gitattributes`, the portal's registry, modeline, filename, shebang, extension, heuristics, `prefer`, popularity. Also the binary, generated, vendored, documentation and detectable flags |
| `units` | The units that own a path: Cargo, npm (with npm and pnpm workspaces), Python, Go, Bazel, Helm and Terraform manifests, the portal's own manifests and globs, and the checkout |
| `profile` | The policy for a classified path: exclusions, dialects, tools by role and run mode, standards, review checklists and the skill |
| `resolve` | `Resolver`: one path's whole answer (`Resolution`) |
| `records` | The whole checkout as the `language` and `unit` records that feed the reserved `Language` and `Unit` kinds |

Linguist's rules come from [`seikika-linguist`](https://github.com/seikika/linguist), our fork of
the `linguist` crate; `src/adapter.rs` is the only file that calls it.

## Use it

The `seikika` command is its user:

```sh
seikika resolve crates/seikika-cli/src/main.rs --portal .seikika   # one path, as JSON
seikika resolve --records --portal .seikika                       # the whole checkout, as NDJSON
```

A portal whose manifest has a `languages` key runs the second as the core connector
`seikika-languages`. `seikika skills preflight PATH` starts its answer with the first.

## Tests

`cargo test -p seikika-languages`: unit tests per module, checkout tests in `tests/resolve.rs`
(Cargo, npm and pnpm workspaces, Python and Go modules, shebangs, `.gitattributes`, dialects,
exclusions, the registry, records), and `names_match_seikika_linguist`, which keeps
`crates/seikika-model/languages/linguist-names.txt` equal to the compiled-in language list.
