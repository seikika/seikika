# Language Statistics: tokei in the Box

*Status: built, 2026-12-05 (D01M92F2SKX621PH8DS7DBGBWTM). About a tool in the box: tokei counts,
and the box carries it (a connector binary that links it), remembers its counts as entities and
reports them. Related: [seikika-and-tools.md](./seikika-and-tools.md),
[connector-standards.md](./connector-standards.md), [packages.md](./packages.md),
[enterprise-federation.md](./enterprise-federation.md) (kind extensions).*

---

## 1. Conclusion

**A portal gets a `Language` kind with real line counts by including one package. Its own kinds
connect to those languages through kind extensions.**

| Part | What it is | Where |
|---|---|---|
| Tool | tokei 15, the library crate without its `cli` feature | [crates.io](https://crates.io/crates/tokei) |
| Connector | `seikika-connector-tokei` (`builtin:tokei`, in-image, stdio): `language` and `code-unit` records | [crate](../../crates/seikika-connector-tokei/README.md) |
| Package | `languages`: the `Language` and `CodeUnit` kinds, with parameters for root, excludes, units and tokei's options | [package](../../packages/languages/README.md) |
| Glue | A kind extension per portal, relating each language's units to that portal's kinds | [S4S's](../../.seikika/standards/languages.yaml) |
| Guides | The connector's and the package's public pages | `/connectors/tokei/`, `/packages/languages/` |

## 2. Generic over repository layouts

The connector knows no layout. An operator names the directories that matter as `units`, each a
group and its directory globs relative to `root`:

| Layout | `units` |
|---|---|
| Rust workspace | `[{group: crate, globs: [crates/*]}]` |
| JavaScript monorepo | `[{group: package, globs: [packages/*, apps/*]}]` |
| Services | `[{group: service, globs: [services/*]}]` |
| Polyrepo checkout, one project | `[{group: repository, globs: [.]}]` with `root` at the checkout |
| Nested monorepo | One include per component portal, each with its own `root` |

`*` stays within one path segment and `**` crosses segments. A directory becomes a unit only when it
holds a counted file, so a glob can't create empty entities. A file counts toward every unit that
contains it, so overlapping groups (a `repository` unit and its `service` units) each see the full
numbers. Units are found from the files tokei reports, without a second directory walk.

## 3. Same numbers as the tool

The connector calls `Languages::get_statistics` on `root` with tokei's own options and reads the
per-file reports. A file's own lines go to its language. A block of another language inside it
(Rust in Markdown, CSS in HTML) goes to that language's `embedded` counts, as tokei's CLI shows
them under the parent. `exclude` patterns go to tokei, which prunes its walk with them, and are
applied again anchored at `root`, so a pattern with a slash means the same thing whatever directory
Seikika runs in.

On this repository on 2026-12-05, the tokei 15.0.0 CLI and the connector agreed on files, code,
comments and blanks for all 29 languages with files, and on the embedded counts of 14 languages
([research log](../research-log.md#languages-from-tokei-2026-12-05)).

## 4. Connecting languages to a portal's kinds

The package can't know a portal's kinds, and it must not name them: a package that related
`Language` to `Service` would break every portal without one. Each `language` record carries its
per-unit counts (`units`), and each `code-unit` record its per-language counts (`languages`). A
portal adds a kind extension under its own namespace that reads those records and relates the
package's entities to its own. The extension's map rules decorate entities and never create them
(D01M8W1HS7H5R80QYAAWY2MXASE).

Seikika for Seikika declares five unit groups: `crate` (`crates/*`), `npm-package` (the
directories with a maintained `package.json`), `standard-package` (`packages/*`), `plugin`
(`plugins/*`) and `repository` (`.`). Its extensions add:

| Kind | Namespace fields | Relations |
|---|---|---|
| `Language` | `s4s.crates`, `s4s.npmPackages`, `s4s.standardPackages`, `s4s.plugins` | `usedByCrate`, `usedByConnector`, `usedByPackageJson`, `usedByStandardPackage`, `usedByPlugin`, `usedByRepository` |
| `CodeUnit` | `s4s.measures`, the id of the entity the directory holds | `measuresCrate`, `measuresPackageJson`, `measuresStandardPackage`, `measuresPlugin`, `measuresRepository` |

A Crate page therefore lists the languages it's written in as inbound relations, and a Language
page lists our crates, connectors and packages written in it.

## 5. Typed fields, raw detail in records

The kinds keep only typed fields: integers, numbers, strings and lists of strings. The meta
scorecards rate an `object` field or a list of objects as opaque (`meta-field/has-shape`). The
per-unit and per-language breakdowns stay in the records, where kind extensions and mappings read
them.

## 6. What it cost

tokei 15 depends on `term_size` and `table_formatter` whatever its features, and its build script
uses `tera`. Those bring two RustSec unmaintained notices, ignored with reasons in
`osv-scanner.toml`, and `thiserror` 1 next to our `thiserror` 2, waived on
`maintainer-dependency/one-version` until a tokei release moves them behind `cli`. The waiver is
pinned to the connector's `Cargo.toml`, so changing the tokei requirement re-checks it.

## Sources

- tokei: README and library docs, <https://github.com/XAMPPRocky/tokei>, <https://docs.rs/tokei/15.0.0>
- tokei's language definitions, <https://github.com/XAMPPRocky/tokei/blob/master/languages.json>
- RustSec advisories RUSTSEC-2020-0163 and RUSTSEC-2026-0559, read from the pinned OSV export
  (`scripts/ci-tools.sh`)
- [D01M92F2SKX621PH8DS7DBGBWTM](../decisions/D01M92F2SKX621PH8DS7DBGBWTM.md),
  [D01M8W1HS7H5R80QYAAWY2MXASE](../decisions/D01M8W1HS7H5R80QYAAWY2MXASE.md),
  [D01M7ZRAJT47W11X5X3FEJ6QTX8](../decisions/D01M7ZRAJT47W11X5X3FEJ6QTX8.md)
