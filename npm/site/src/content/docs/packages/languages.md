---
title: Languages
description: Add tokei line counts to languages and see which services or directories contain each language.
sidebar:
  label: Overview
  order: 1
---

Use the languages package to see how much code each language contributes and which services contain it. Seikika resolves files using GitHub Linguist’s language names. The package adds tokei’s line counts to each matching `Language` entity. A directory you select becomes a `CodeUnit` with its primary language and a link to each language it contains. [File resolution](/operators/languages/)

## Configure the units

In `.seikika/seikika.yaml`, add a `languages` section to enable file resolution. Keep any existing profiles. Add the following package to `include`. The `units` parameter selects directories for per-project counts. Omit it if you only need totals by language.

```yaml
languages: {}
include:
  - package: github:seikika/seikika/packages/languages@v0.10.0
    with:
      exclude: [vendor, services/*/fixtures]
      units:
        - {group: service, globs: [services/*]}
        - {group: library, globs: [libs/*]}
        - {group: repository, globs: [.]}
```

Install `seikika-connector-tokei` 0.10.0 alongside the 0.10.0 CLI and its starter connectors. The connector includes the tokei library. From the checkout root, install the package and generate a report. [Install a connector](/start/install/#install-a-connector)

```sh
seikika install .seikika
seikika report .seikika -o html --out languages-report.html
```

Open the report and select **Catalog → Language**. Open a language and look for **Tokei code** under **Every field**. If the language has no tokei counts, check the connector’s filters and whether tokei recognizes its files. [Parameter reference](/packages/languages/reference/) · [Connector settings](/connectors/tokei/reference/)

## Connect languages to your kinds

If your portal already defines a `Service` kind with IDs such as `service:web`, add this extension to link each language to its services. The `slug` identifies the Linguist language. The list in `linguistTotals.units` includes all services counted under that slug.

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

## Upgrade to 0.10

In 0.10, Seikika creates the `Language` entities when the manifest includes a `languages` section. The languages package adds tokei’s counts to those entities. [Resolve files to languages and owners](/operators/languages/)

1. Upgrade the CLI and tokei connector to 0.10.0 and change the languages package pin to `v0.10.0`. Add `languages: {}` if your portal has no language configuration.
2. Update scorecards and views that read tokei counts. For example, change `entity.code` to `entity.tokei.code`. The core’s `entity.files` counts files identified by the resolver. Use `entity.tokei.files` for tokei’s file count.
3. Update language extensions to use `'language:' + record.slug` and to read counts and units from `record.linguistTotals`. For example, tokei’s `BASH` and `Shell` share the slug `shell`. Their counts appear together on `language:shell`.
4. Run `seikika install .seikika` to refresh the lockfile. Generate the HTML report above and check a language your team maintains.

Seikika’s own portal relates languages to its crates, connectors, npm manifests, standard packages and plugins this way. [Seikika for Seikika’s extensions](https://github.com/seikika/seikika/blob/main/.seikika/standards/languages.yaml) · [Package source](https://github.com/seikika/seikika/tree/main/packages/languages)
