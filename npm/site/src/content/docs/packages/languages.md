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
  - package: github:seikika/seikika/packages/languages@v0.7.0
    with:
      exclude: [vendor, services/*/fixtures]
      units:
        - {group: service, globs: [services/*]}
        - {group: library, globs: [libs/*]}
        - {group: repository, globs: [.]}
```

The package and the `seikika-connector-tokei` binary are available since Seikika 0.6. [Install the connector](/start/install/#install-a-connector) from the same release as the CLI. [Parameter reference](/packages/languages/reference/) · [Connector settings](/connectors/tokei/reference/)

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

Seikika’s own portal relates languages to its crates, connectors, npm manifests, standard packages and plugins this way. [Seikika for Seikika’s extensions](https://github.com/seikika/seikika/blob/main/.seikika/standards/languages.yaml) · [Package source](https://github.com/seikika/seikika/tree/main/packages/languages)
