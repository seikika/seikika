# Languages

[Add line counts to a language or unit](https://seikika.com/packages/languages/).

To compare the languages in a repository, include this package. It adds tokei's line counts to the
reserved `Language` kind as `tokei.*` fields, and to the reserved `Unit` kind for each directory
its `units` name. The core decides which languages a checkout has, with GitHub Linguist's rules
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
        - {group: cargo, globs: [services/*]}
        - {group: npm, globs: [web/*]}
```

Every parameter is optional. The portal needs a `languages` section, even an empty one, because
the core creates the `Language` entities that the package's counts land on. With no `units` you get
tokei's counts on every language in the checkout. Each `units` entry names a group and the directory globs that belong to it, so the
package fits any layout: `crates/*` for a Rust workspace, `packages/*` for a JavaScript monorepo,
`services/*` for services, or `.` for the whole checkout. `*` matches within one path segment
and `**` across segments. A file counts toward every unit that contains it, so overlapping groups
each get the full numbers.

A group names the ecosystem of the core's units it counts: `cargo`, `npm`, `python`,
`standard-package`, `agent-plugin`, an ecosystem your `languages.units.manifests` declares, or
`repository` for `.`. The counts for `services/api` in the `cargo` group then land on
`unit:cargo/services/api`, the Unit the core found from its `Cargo.toml`. A directory the core has
no unit for reaches no entity, because the package adds facts and never entities
([shared language and unit records](../../docs/decisions/D01M9G7X9HH856F7EC2M41ZZ1SE.md)); `seikika
report` lists it among the orphans.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `owner` | `group:maintainers` | Who owns the meaning of the `tokei` fields |
| `root` | `.` | The directory counted, relative to where Seikika runs |
| `exclude` | `[]` | `.gitignore`-style patterns relative to `root`, skipped as well as `.gitignore`, `.ignore` and `.tokeignore` |
| `units` | `[]` | `{group, globs}` entries: the core ecosystem and the directories of its units to count |
| `types` | all | tokei language names to count, such as `[Rust, TypeScript]` |
| `hidden`, `noIgnore`, `treatDocStringsAsComments` | `false` | tokei's options of the same names |

## What you get

| Kind | Id | Fields |
| --- | --- | --- |
| `Language` (the core's, extended) | `language:<slug>` such as `language:rust` or `language:cpp` | Under `tokei.`: `name` (tokei's names, such as `BASH, Shell, Zsh`), `literate`, `files`, `code`, `comments`, `blanks`, `lines`, `codeShare` (percent of all code), `commentRatio` (null when tokei has no counts for the language), the `embeddedFiles`, `embeddedCode`, `embeddedComments` and `embeddedBlanks` of blocks inside other files (such as Rust in Markdown), `inaccurate` and `unitCount` |
| `Unit` (the core's, extended) | `unit:<ecosystem>/<path>` such as `unit:cargo/crates/api` | Under `tokei.`: `code`, `comments`, `blanks` and `lines`. The Unit keeps the core's `files`, `languages` and `primaryLanguage`, which Linguist decides |

The connector maps tokei's language names to Linguist's, so its counts land on the language the
core found: `BASH`, `Shell` and `Zsh` count toward `language:shell`, `C Header` toward `language:c`.
tokei languages that share a Linguist language are summed: the package reads each record's
`linguistTotals` and each unit's `linguistLanguages`, never one tokei language's counts alone. A language tokei counts that no file resolves to, such as code embedded in
Markdown alone, reaches no entity.

**Upgrading from 0.9.** The package no longer declares `Language`. Add `languages: {}` to the
manifest, and read `entity.tokei.code` where you read `entity.code` (likewise every count). A kind
extension's map of `tokei/language` keys by `'language:' + record.slug`, not `record.id`, and reads
`record.linguistTotals` (its `units` included) rather than the record's own counts.

**Upgrading from 0.10.** The package no longer declares `CodeUnit`. Rename each `units` group to the
ecosystem of the core's units in its directories, such as `crate` to `cargo`, and read
`entity('unit:cargo/crates/api').tokei.code` where you read `entity('code-unit:crate/crates/api').code`.
tokei's per-unit file count and primary language are gone: read the Unit's own `files` and
`primaryLanguage`. The connector still emits `code-unit` records, so a portal that needs the old
kind can declare it over them in its own manifest.

## Connect languages to your own kinds

Each Unit already names the entity it is through the core's `languages.units.attach`, and the
Language page lists the units written in it. For anything else, each `language` record carries its
per-unit counts in `units`, and each `code-unit` record its per-language counts in `languages`. Relate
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
        usedByService: "record.linguistTotals.units.filter(u, u.group == 'cargo').map(u, 'service:' + u.name)"
```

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

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `hidden` and source counts by language.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/languages/tests` and inspect the 10 fixture checks.
This check covers Tokei language counts. Verify other provider versions separately.
A language absent from the result may be excluded or unrecognized. Check the selected units before reporting zero.
