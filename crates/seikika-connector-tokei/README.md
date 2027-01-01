# seikika-connector-tokei

This connector counts lines of code, comments and blanks per language. It links the
[tokei](https://github.com/XAMPPRocky/tokei) library into the binary, so no `tokei` executable is
needed, and the counts match `tokei <root>` run with the same options.

Use the connector binary from the same release as your Seikika CLI. If you build from source, build both from the same checkout.

## Use the connector

Include the [languages package](https://github.com/seikika/seikika/tree/main/packages/languages) for a ready-made `Language`
kind, or declare the connector yourself with `package: builtin:tokei`. Every configuration key is
optional:

| Key | Meaning |
| --- | --- |
| `root` | Directory to count, relative to the portal's working directory. Default `.` |
| `exclude` | `.gitignore`-style patterns relative to `root`, skipped as well as `.gitignore`, `.ignore` and `.tokeignore` |
| `hidden`, `noIgnore`, `treatDocStringsAsComments` | tokei's options of the same names |
| `types` | tokei language names to count, such as `["Rust", "TypeScript"]` |
| `units` | `[{group, globs}]`: directories to break the counts down by, such as `{group: cargo, globs: ["crates/*"]}`. The languages package lands each on the core's `unit:<group>/<path>`, so name the group after the ecosystem |
| `files` | `true` to also offer `source-file` records. Default `false` |

It emits three record kinds:

- `language` (`language:<id>`): one per language found, with `files`, `code`, `comments`,
  `blanks`, `lines`, `codeShare`, the `embedded` counts of blocks inside other files, and the
  per-unit counts in `units`. `linguist` is the GitHub Linguist name of the language, when there
  is one, and `slug` the id of the reserved `Language` it adds to (`BASH` is `Shell`, `shell`);
  each `units` row and each code unit's `languages` row carries the `slug` too. `linguistTotals`
  sums every tokei language with the same `slug` (`C` and `C Header`): the same counts, `name`
  (their tokei names), `unitCount` and merged `units`. Every record in the group carries the same
  totals, so a portal keyed by slug gets the sum whichever record it reads last.
- `code-unit` (`code-unit:<group>/<path>`): one per unit directory with counted files, with its
  totals, `primary` language and per-language `languages` rows, plus `linguistLanguages`: the
  same rows summed by `slug`, most code first. Offered only with `units`. The languages package
  adds its line counts to the core's `unit:<group>/<path>` ([shared language and unit records](../../docs/decisions/D01M9G7X9HH856F7EC2M41ZZ1SE.md)).
- `source-file` (`source-file:<path>`): one per counted file, as `tokei --files` lists them, with
  its `language` id, the language's `name` and `slug`, and the file's `code`, `comments`, `blanks`
  and `lines`.
  Offered only with `files: true`. The connector advertises only the kinds its configuration
  offers, so a manifest declares only the kinds it maps.

```sh
seikika connector drive --kinds language,code-unit \
  --config '{"units":[{"group":"cargo","globs":["crates/*"]}]}' -- seikika-connector-tokei
```

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Count lines of code by language](https://seikika.com/connectors/tokei/)
- [Connector source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-tokei/src)
