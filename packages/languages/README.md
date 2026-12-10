# Languages

This operator SDLC package is the box for language statistics. It adds tokei's line counts to the
reserved `Language` kind as `tokei.*` fields, and an optional `CodeUnit` kind that breaks them down
by directory. The core decides which languages a checkout has, with GitHub Linguist's rules
([file resolution](../../docs/design/file-resolution.md)); tokei counts their lines. The tool is
[tokei](https://github.com/XAMPPRocky/tokei): the `builtin:tokei` connector links the tokei library,
so no `tokei` executable is installed, and its counts match `tokei <root>` with the same options.

## Include it

```yaml
languages: {}   # the core feeds Language; add profiles here as you need them
include:
  - package: github:seikika/seikika/packages/languages@<tag>
    with:
      root: .
      exclude: [vendor, "**/fixtures"]
      units:
        - {group: service, globs: [services/*]}
        - {group: library, globs: [libs/*]}
```

Every parameter is optional. The portal needs a `languages` section, even an empty one, because
the core creates the `Language` entities that the package's counts land on. With no `units` you get
tokei's counts on every language in the checkout. Each `units` entry names a group and the directory globs that belong to it, so the
package fits any layout: `crates/*` for a Rust workspace, `packages/*` for a JavaScript monorepo,
`services/*/src` for services, or `.` for the whole checkout. `*` matches within one path segment
and `**` across segments. A directory with counted files becomes a `CodeUnit`. A file counts toward
every unit that contains it, so overlapping groups each get the full numbers.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `owner` | `group:maintainers` | Who owns the meaning of the `tokei` fields and of `CodeUnit` |
| `root` | `.` | The directory counted, relative to where Seikika runs |
| `exclude` | `[]` | `.gitignore`-style patterns relative to `root`, skipped as well as `.gitignore`, `.ignore` and `.tokeignore` |
| `units` | `[]` | `{group, globs}` entries that define code units |
| `types` | all | tokei language names to count, such as `[Rust, TypeScript]` |
| `hidden`, `noIgnore`, `treatDocStringsAsComments` | `false` | tokei's options of the same names |

## What you get

| Kind | Id | Fields |
| --- | --- | --- |
| `Language` (the core's, extended) | `language:<slug>` such as `language:rust` or `language:cpp` | Under `tokei.`: `name` (tokei's names, such as `BASH, Shell, Zsh`), `literate`, `files`, `code`, `comments`, `blanks`, `lines`, `codeShare` (percent of all code), `commentRatio` (null when tokei has no counts for the language), the `embeddedFiles`, `embeddedCode`, `embeddedComments` and `embeddedBlanks` of blocks inside other files (such as Rust in Markdown), `inaccurate` and `unitCount` |
| `CodeUnit` | `code-unit:<group>/<path>` | `group`, `name`, `path`, the same counts, `primary` language and its `primaryShare`, `languages` (slugs, most code first) and `languageCount` |

The connector maps tokei's language names to Linguist's, so its counts land on the language the
core found: `BASH`, `Shell` and `Zsh` count toward `language:shell`, `C Header` toward `language:c`.
tokei languages that share a Linguist language are summed: the package reads each record's
`linguistTotals` and each unit's `linguistLanguages`, never one tokei language's counts alone. A language tokei counts that no file resolves to, such as code embedded in
Markdown alone, reaches no entity.

**Upgrading from 0.9.** The package no longer declares `Language`. Add `languages: {}` to the
manifest, and read `entity.tokei.code` where you read `entity.code` (likewise every count). A kind
extension's map of `tokei/language` keys by `'language:' + record.slug`, not `record.id`, and reads
`record.linguistTotals` (its `units` included) rather than the record's own counts.

A `CodeUnit` relates to each `Language` it contains (`languages`) and to the one with the most code
(`primaryLanguage`). The Language page lists those units as inbound relations.

## Connect languages to your own kinds

The package can't know your kinds, so each `language` record carries its per-unit counts in
`units`, and each `code-unit` record its per-language counts in `languages`. Relate
them to your kinds with a kind extension under your own namespace. Its map rules decorate existing
`Language` entities and never create them:

```yaml
kindExtensions:
  - kind: Language
    namespace: acme
    owner: group:platform
    relations: {usedByService: {to: Service, many: true, unresolved: ignore}}
    map:
    - from: tokei/language
      id: "'language:' + record.slug"
      set: "{}"
      relations:
        usedByService: >-
          record.linguistTotals.units.filter(u, u.group == 'service')
            .map(u, 'service:' + u.name)
```

Seikika for Seikika does this to link languages to its crates, npm manifests and standard
packages ([`.seikika/standards/languages.yaml`](../../.seikika/standards/languages.yaml)).

## Requirements and tests

The package needs the `seikika-connector-tokei` binary beside `seikika`, on `PATH` or in
`SEIKIKA_CONNECTORS_DIR`. A Seikika release ships it from the first release after 0.5.0; in a
checkout, run `cargo build -p seikika-connector-tokei`.

`seikika test packages/languages/tests` checks the kinds against
[`tests/fixtures/tokei.ndjson`](tests/fixtures/tokei.ndjson). That fixture is the connector's own
output for a small polyglot monorepo, with the test portal's `units` and `exclude`:

```sh
seikika connector drive --kinds language,code-unit --config "$config" -- seikika-connector-tokei
```

[Operator guide](https://seikika.com/connectors/tokei/) ·
[Package page](https://seikika.com/packages/languages/) ·
[Connector source](../../crates/seikika-connector-tokei/README.md)
