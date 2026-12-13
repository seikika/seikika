---
title: Languages
description: Add tokei's line counts to the portal's languages and to the units you name, for any repository layout.
sidebar:
  label: Overview
  order: 1
---

Include the languages package to add tokei’s counts of files, code, comment and blank lines, and each language’s share of all code, to every `Language` entity in your portal. Name the directories that matter to you as units, and the package adds their line counts too. The [tokei connector](/connectors/tokei/) links the tokei library, so no tokei install is needed. [Pin and install a package](/packages/#pin-and-install)

## Configure the units

Add the package to your portal manifest. Every parameter is optional. Without `units`, only the Language entities get counts. Each unit group pairs the ecosystem of the projects in some directories with their globs: `cargo` for `crates/*` in a Rust workspace, `npm` for `packages/*` in a JavaScript monorepo, or `repository` for `.`, the whole checkout. Naming the ecosystem lets the counts land on the units Seikika finds from each project's manifest.

```yaml
include:
  - package: github:seikika/seikika/packages/languages@v0.11.0
    with:
      exclude: [vendor, services/*/fixtures]
      units:
        - {group: cargo, globs: [services/api]}
        - {group: npm, globs: [services/web]}
        - {group: python, globs: [libs/*]}
        - {group: repository, globs: [.]}
```

Install the `seikika-connector-tokei` binary from the same release as the CLI. [Install the connector](/start/install/#install-a-connector). [Parameter reference](/packages/languages/reference/) · [Connector settings](/connectors/tokei/reference/)

## Connect languages to your kinds

The core relates each unit to the entity it is, such as a crate or an npm package, through `languages.units.attach`, so a crate's page lists the languages its unit is written in. For other relations, the package does not define your kinds, so each `language` record carries its per-unit counts. Relate languages to your own kinds with a kind extension under your namespace. Its map rules add relations to existing Language entities and never create new ones:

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
          record.linguistTotals.units.filter(u, u.path.startsWith('services/'))
          .map(u, 'service:' + u.name)
```

## Upgrade an older manifest

In Seikika 0.11, every portal has a `Language` kind, and the core creates its entities when the manifest has a `languages` section ([Resolve files to languages and owners](/operators/languages/)). The package then adds tokei’s counts to those entities instead of declaring `Language` itself:

1. Add `languages: {}` to the manifest that includes the package.
2. Read each count under `tokei`: `entity.tokei.code` where you read `entity.code`.
3. Key a kind extension’s map by `'language:' + record.slug` instead of `record.id`, and read `record.linguistTotals` instead of the record’s own counts. The slug is the language’s Linguist name in lower case, such as `shell` for tokei’s `BASH`; `linguistTotals` sums every tokei language with that slug.

## Upgrade to 0.11

From Seikika 0.11, the package adds each unit's line counts to the portal's own `Unit` entities, the ones the core finds from manifests such as `Cargo.toml` and `package.json`. It no longer declares a `CodeUnit` kind, so each project has one page.

1. Rename each `units` group to the ecosystem of the core's units in those directories: `cargo`, `npm`, `python`, `go`, `standard-package`, `agent-plugin`, or `repository` for `.`. The counts for `services/api` in the `cargo` group then land on `unit:cargo/services/api`.
2. Read the counts under `tokei`: `entity('unit:cargo/services/api').tokei.code` where you read `entity('code-unit:service/services/api').code`.
3. Read the unit's file count and primary language from the core's `files` and `primaryLanguage`, which follow Linguist's rules.

A directory the core finds no unit for reaches no entity, and `seikika report` lists it among the orphans. The connector still emits `code-unit` records, so a portal that needs the old kind can declare it over them in its own manifest.

[Package source](https://github.com/seikika/seikika/tree/main/packages/languages)
