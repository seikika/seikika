---
title: Tokei connector configuration
description: Settings, defaults, record shapes and likely failures for the tokei line-counting connector.
sidebar:
  label: Configuration
  order: 2
---

If you use the [languages package](/packages/languages/), set these options in the package parameters. For a direct connection, use the same names under the connector’s `config` in `seikika.yaml`.

[Install a connector](/start/install/#install-a-connector) · [Connector overview](/connectors/tokei/) · [Worked example](/connectors/tokei/example/)

## Settings

Every setting is optional. An empty `config` counts every language under the working directory.

| Setting | Default | How to use it |
| --- | --- | --- |
| `root` | `.` | Directory to count, relative to the directory Seikika runs in. Point it at a checkout or at one project inside a monorepo. |
| `exclude` | `[]` | `.gitignore`-style patterns relative to `root`, such as `vendor` or `services/*/fixtures`. tokei already skips what `.gitignore`, `.ignore` and `.tokeignore` list. |
| `hidden` | `false` | Count hidden files and directories, as `tokei --hidden`. |
| `noIgnore` | `false` | Count files the ignore files would skip, as `tokei --no-ignore`. |
| `treatDocStringsAsComments` | `false` | Count documentation strings, such as Python docstrings, as comments instead of code. |
| `types` | all languages | tokei language names, such as `["Rust", "TypeScript"]`. Display names (`C++`) and tokei keys (`CPlusPlus`) both work. |
| `files` | `false` | Also emit one `source-file` record per counted file. Declare that kind as well. |
| `units` | `[]` | List of `{group, globs}`. `group` is a lowercase slug. Each glob matches directories relative to `root`: `*` stays in one path segment, `**` crosses segments and `.` is `root` itself. |
| `units[].group` | Required slug | Names the kind of directory. It becomes part of the `code-unit` record’s ID. With the languages package, name the ecosystem of the projects in those directories, such as `cargo` or `npm`, so the counts land on the portal’s `unit:<group>/<path>`. |
| `units[].globs` | Required, one or more | Directory globs for that group. A directory becomes a unit only when it contains a counted file. |

## Declare the connector

The languages package declares the connector for you. In a standalone manifest, declare the record kinds. Declare `code-unit` only when you set `units`:

```yaml
connectors:
  - name: tokei
    package: builtin:tokei
    runtime: in-image
    config:
      root: .
      exclude: [vendor]
      units:
        - {group: cargo, globs: [services/*]}
        - {group: repository, globs: [.]}
    records: [language, code-unit]
    refresh: {language: [external_ids], code-unit: [external_ids]}
    freshness: {language: 15m, code-unit: 15m}
```

## Read the records

| Kind | External ID | Data |
| --- | --- | --- |
| `language` | `language:<id>`, where `<id>` is tokei’s key in lower case: `rust`, `cplusplus`, `tsx` | `id`, `name`, `linguist` (the GitHub Linguist name, such as `Shell` for `BASH`, or `null`), `slug` (the matching `Language` entity is `language:<slug>`, such as `language:shell`), `literate`, `files`, `code`, `comments`, `blanks`, `lines`, `codeShare` (percent of all counted code, one decimal), `embedded` (`files`, `code`, `comments`, `blanks`, `lines` of blocks inside other languages’ files), `inaccurate`, `units`, one `{group, name, path, files, code, comments, blanks, lines}` per unit with files in the language, and `linguistTotals`: the same counts summed over every tokei language with this `slug` (`C` and `C Header`), with their `name`s, `unitCount` and merged `units` |
| `code-unit` | `code-unit:<group>/<path>`, such as `code-unit:npm/services/web` | `group`, `name` (the directory’s own name; the root unit takes the root directory’s name), `path`, the same counts, `primary` (the language with the most code, or `null`) and `languages`, one row per language with its counts and `codeShare` within the unit, most code first, and `linguistLanguages`, the same rows summed by `slug` |

A file counts toward every unit that contains it, so a `repository` unit at `.` and a `cargo` unit under it both report the crate’s files. A literate language such as Markdown counts its prose as comments. Its fenced code blocks count as embedded code of their own language.

## Fix a likely failure

| Symptom | Cause and fix |
| --- | --- |
| The connector exits at start with `unit glob "/srv/*" must be relative to root` | Write unit globs relative to `root`, without `..`. |
| `unknown tokei language "Typescript"` | Use tokei’s spelling, `TypeScript`. The [tokei language list](https://github.com/XAMPPRocky/tokei/blob/master/languages.json) has every key and display name. |
| A resync fails with `root … is not a directory` | `root` resolves against the directory Seikika runs in. Use an absolute path or run Seikika from the checkout. |
| Generated or vendored code inflates the counts | Add it to `.gitignore`, a `.tokeignore` file or `exclude`. |
| A language shows `inaccurate: true` | tokei could not read one of its files, for example because of permissions. The counts omit that file. |

To check a number by hand, run the tokei executable with the same options from `root`, for example `tokei --exclude vendor`. Its totals match the `language` records.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-tokei/src) · [Portal manifest](/operators/manifest/)
