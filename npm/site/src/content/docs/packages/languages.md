---
title: Languages
description: Add Language and CodeUnit entities with real line counts from tokei, for any repository layout.
sidebar:
  label: Overview
  order: 1
---

Include the languages package to add a `Language` entity for every language in your code, with tokei’s counts of files, code, comment and blank lines and each language’s share of all code. Name the directories that matter to you as units, and each one becomes a `CodeUnit` with its primary language and a relation to every language it contains. The [tokei connector](/connectors/tokei/) links the tokei library, so no tokei install is needed. [Pin and install a package](/packages/#pin-and-install)

## Configure the units

Add the package to your portal manifest. Every parameter is optional. Without `units` you get Language entities only. Each unit group pairs a name with the directory globs of one layout: `services/*` for services, `crates/*` for a Rust workspace, `packages/*` for a JavaScript monorepo, or `.` for the whole checkout.

```yaml
include:
  - package: github:seikika/seikika/packages/languages@v0.9.0
    with:
      exclude: [vendor, services/*/fixtures]
      units:
        - {group: service, globs: [services/*]}
        - {group: library, globs: [libs/*]}
        - {group: repository, globs: [.]}
```

Install the `seikika-connector-tokei` binary from the same release as the CLI. [Install the connector](/start/install/#install-a-connector). [Parameter reference](/packages/languages/reference/) · [Connector settings](/connectors/tokei/reference/)

## Connect languages to your kinds

The package does not define your kinds, so each `language` record carries its per-unit counts. Relate languages to your own kinds with a kind extension under your namespace. Its map rules add relations to existing Language entities and never create new ones:

```yaml
kindExtensions:
  - kind: Language
    namespace: acme
    owner: group:platform
    relations: {usedByService: {to: Service, many: true, unresolved: ignore}}
    map:
    - from: tokei/language
      id: "'language:' + record.id"
      set: "{}"
      relations:
        usedByService: "record.units.filter(u, u.group == 'service').map(u, 'service:' + u.name)"
```

## Upgrade to 0.10

From Seikika 0.10, every portal has a `Language` kind, and the core creates its entities when the manifest has a `languages` section ([Resolve files to languages and owners](/operators/languages/)). The package then adds tokei’s counts to those entities instead of declaring `Language` itself:

1. Add `languages: {}` to the manifest that includes the package.
2. Read each count under `tokei`: `entity.tokei.code` where you read `entity.code`.
3. Key a kind extension’s map by `'language:' + record.slug` instead of `record.id`, and read `record.linguistTotals` instead of the record’s own counts. The slug is the language’s Linguist name in lower case, such as `shell` for tokei’s `BASH`; `linguistTotals` sums every tokei language with that slug.

Seikika’s own portal relates languages to its crates, connectors, npm manifests, standard packages and plugins this way. [Seikika for Seikika’s extensions](https://github.com/seikika/seikika/blob/main/.seikika/standards/languages.yaml) · [Package source](https://github.com/seikika/seikika/tree/main/packages/languages)
